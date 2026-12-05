/**
 * ⛔⛔ **THE SPLASH KEEPS ONE SCHEDULE ACROSS FOUR FILES.**
 *
 * `window.css` fades it, `Splash.tsx` decides when to hand off to the
 * application, `main.rs` holds the deadline that closes the window if the page
 * never answers, and `splash_macos.rs` runs the whole thing natively on a Mac.
 * ⚠ If any two of them disagree the window either closes while the logo is
 * still playing or sits on its last frame after the app is ready.
 *
 * ## ⛔ WHAT THIS FILE USED TO BE, AND WHY IT IS A THIRD OF THE SIZE
 *
 * ▶ The splash was a hand-authored leap: a figure carried along
 * `arc(u) = 51 − 17u − 78·sin(πu)`, scaled by `0.1333 × 15^u`, sampled every 5 %
 * into twenty-one CSS keyframes — and implemented a **second time** in Core
 * Animation for macOS. Most of this file existed to sample both and prove they
 * had not drifted apart.
 *
 * ▶ Owner, 2026-09-17: *"just play this gif here for like 3.5-4 seconds"*. A GIF
 * animates itself, so both curve implementations and the gate over them are
 * gone. What is left is the part that was always the real risk: four files
 * counting the same milliseconds.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import { LEAVE_MS, SCAN_MS, STILL_MS, SWEEPS, SWEEP_MS } from '../intro-kit/scan/scan.js';
import { stripComments } from '../styles/tokens.parse';

const CSS = stripComments(readFileSync(join(__dirname, 'window.css'), 'utf8'));
const SPLASH_TSX = readFileSync(join(__dirname, 'Splash.tsx'), 'utf8');
const MAIN_RS = readFileSync(join(__dirname, '..', '..', 'src-tauri', 'src', 'main.rs'), 'utf8');

/** A `--name: 1234ms` duration from the stylesheet, in milliseconds. */
function cssDuration(name: string): number {
  const found = new RegExp(`--${name}:\\s*(\\d+)ms`).exec(CSS);
  expect(found, `window.css declares no --${name}`).not.toBeNull();
  return Number(found?.[1]);
}

/**
 * The page's two numbers. ⛔ Both are the intro kit's (`SCAN_MS`, `LEAVE_MS`, the owner
 * 2026-12-04: two sweeps of 2 s, then the app), never numbers of the page's own.
 */
function tsConstant(name: 'PLAY_MS' | 'LEAVE_MS'): number {
  if (name === 'PLAY_MS') {
    expect(SPLASH_TSX).toMatch(/\bSCAN_MS\b|scanLength\(/);
    return SCAN_MS;
  }
  expect(SPLASH_TSX).toMatch(/\bLEAVE_MS\b/);
  expect(SPLASH_TSX, "the fade is the kit's").not.toMatch(/const LEAVE_MS = /);
  return LEAVE_MS;
}

describe('the splash window keeps one schedule', () => {
  it('finds the numbers at all', () => {
    // ⛔ The canary. Without it a rename makes every comparison below compare
    // `undefined` with `undefined` and pass.
    expect(cssDuration('play-duration')).toBeGreaterThan(0);
    expect(cssDuration('leave-duration')).toBeGreaterThan(0);
    expect(tsConstant('PLAY_MS')).toBeGreaterThan(0);
    expect(tsConstant('LEAVE_MS')).toBeGreaterThan(0);
  });

  it('⛔ the page and the stylesheet count the same milliseconds', () => {
    expect(tsConstant('PLAY_MS')).toBe(cssDuration('play-duration'));
    expect(tsConstant('LEAVE_MS')).toBe(cssDuration('leave-duration'));
  });

  /**
   * ⛔⛔ **THE SCANNER OVER THE ICON, SILENT** (the owner, 2026-12-04: *"the same thing as the
   * website does on the freallyproducts.com main page with the logo …, where that scanner type of
   * bar goes down it"*; *"2 times … 2 seconds for each one, that would be 4 seconds"*; *"no
   * music, nothing else"*). The kit draws it: the logo at 470 px, the band sweeping twice.
   */
  it("⛔ is the kit's scanner over the icon, two sweeps of 2 s, and no sound", () => {
    expect(SPLASH_TSX).toMatch(/mountScan\(/);
    expect(SPLASH_TSX).toMatch(/from '\.\.\/intro-kit\/scan\/scan\.js'/);
    expect(SPLASH_TSX).not.toMatch(
      /<canvas|intro-kit\/core|intro-kit\/scene-|\.wav'|AudioContext|new Audio|createIntro/,
    );
    expect([SWEEPS, SWEEP_MS, SCAN_MS]).toEqual([2, 2000, 4000]);
    expect(STILL_MS).toBeLessThan(tsConstant('PLAY_MS'));
  });

  /**
   * ⛔⛔ **RUST'S DEADLINE OUTLASTS THE PAGE'S OWN SCHEDULE.**
   *
   * ⚠ `main.rs` closes the splash if the page never calls `splash_finished` —
   * a webview that failed to start must not leave a window over the desktop for
   * ever. ▶ So the deadline has to be LONGER than the page's own plan, or it
   * closes a splash that is working.
   */
  it('⛔ the backstop outlasts the animation it is backing up', () => {
    const rustConstant = (name: string): number => {
      const found = new RegExp(`const ${name}: u64 = ([0-9+ ]+);`).exec(MAIN_RS);
      expect(found, `main.rs declares no ${name}`).not.toBeNull();
      return String(found?.[1])
        .split('+')
        .reduce((total, part) => total + Number(part.trim()), 0);
    };

    // ⛔⛔ **RUST HOLDS ITS OWN COPY OF THE PAGE'S TOTAL.** ▶ `SPLASH_MS` is
    // play + fade, written out in `main.rs` as `3900 + 420`. It was `2520 + 420`
    // — the leap's schedule — and nothing but this assertion would have noticed
    // it still saying so after the animation was replaced.
    expect(rustConstant('SPLASH_MS')).toBe(tsConstant('PLAY_MS') + tsConstant('LEAVE_MS'));

    // ⚠ And the watchdog outlasts the whole of it. It exists for a page that
    // never started; firing it while the logo is playing closes a splash that is
    // working.
    expect(rustConstant('SPLASH_GRACE_MS')).toBeGreaterThan(0);
  });

  /**
   * ⛔⛔ **A Mac hands over when ITS splash ends** (2026-11-17). macOS draws its splash natively and
   * still plays the old logo (`splash_macos.rs`, 3.9 s); the page's intro is 8.1 s. Handing over at
   * `SPLASH_MS` there left four seconds of nothing between the faded logo and the app's window.
   */
  it('⛔ on macOS the hand-off is the native splash’s own play and fade', () => {
    const mac = /#\[cfg\(target_os = "macos"\)\]\s*fn open_splash[\s\S]*?\n\}\n/.exec(MAIN_RS)?.[0];
    expect(mac, 'main.rs has no macOS open_splash').toBeDefined();
    expect(mac).toContain('Some(splash_macos::PLAY_MS + splash_macos::LEAVE_MS)');
    // ⛔ And the native splash plays the kit's two sweeps too (its GIF is one sweep, looped twice).
    const macOs = readFileSync(
      join(__dirname, '..', '..', 'src-tauri', 'src', 'splash_macos.rs'),
      'utf8',
    );
    expect(Number(/pub const PLAY_MS: u64 = (\d+);/.exec(macOs)?.[1])).toBe(SCAN_MS);
    expect(mac).not.toContain('Some(SPLASH_MS)');
  });

  /**
   * ⛔ **Reduced motion:** the same icon, still and silent, and the stage does not fade.
   */
  it('⛔ does not fade under reduced motion', () => {
    const block = /@media\s*\(prefers-reduced-motion:\s*reduce\)\s*\{([\s\S]*?)\n\}/.exec(CSS)?.[1];
    expect(block, 'window.css has no reduced-motion block').toBeDefined();
    expect(block).toContain('transition: none');
  });

  /**
   * ⛔ **Nothing but the logo.** Owner: *"nothing else around it, no form, no
   * exit button, nothing"*. ⚠ A splash that grew a control would also need a
   * way to dismiss it, a focus order and a translation — none of which this
   * window has, because it has no interface at all.
   */
  it('⛔ draws no controls', () => {
    for (const tag of ['<button', '<form', '<input', '<a ']) {
      expect(SPLASH_TSX, `the splash renders ${tag}`).not.toContain(tag);
    }
    expect(CSS, 'the splash takes pointer events').toContain('pointer-events: none');
  });
});
