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

import { stripComments } from '../styles/tokens.parse';

const CSS = stripComments(readFileSync(join(__dirname, 'window.css'), 'utf8'));
const SPLASH_TSX = readFileSync(join(__dirname, 'Splash.tsx'), 'utf8');
const SPLASH_GIF = readFileSync(join(__dirname, '..', 'assets', 'splash', 'splash.gif'));
const MAIN_RS = readFileSync(join(__dirname, '..', '..', 'src-tauri', 'src', 'main.rs'), 'utf8');

/** A `--name: 1234ms` duration from the stylesheet, in milliseconds. */
function cssDuration(name: string): number {
  const found = new RegExp(`--${name}:\\s*(\\d+)ms`).exec(CSS);
  expect(found, `window.css declares no --${name}`).not.toBeNull();
  return Number(found?.[1]);
}

/** A `const NAME = 1234;` from the splash component. */
function tsConstant(name: string): number {
  const found = new RegExp(`const ${name} = (\\d+);`).exec(SPLASH_TSX);
  expect(found, `Splash.tsx declares no ${name}`).not.toBeNull();
  return Number(found?.[1]);
}

/**
 * How long one pass of the GIF lasts, in milliseconds, read out of the file.
 *
 * ⛔⛔ **MEASURED, NOT DECLARED.** ▶ `PLAY_MS` claims to be two whole loops of
 * this artwork. That claim is only true of *this* file: drop in a logo of a
 * different length and the splash either cuts mid-animation or holds on a still
 * frame, and nothing else in the product would notice. ⚠ This walks the GIF's
 * graphic-control blocks and adds up their delays, which is the only way to
 * know.
 */
function gifLoopMs(): number {
  const bytes = SPLASH_GIF;
  let at = 13;
  // ⚠ Past the global colour table, whose size is in the low bits of the flags.
  if ((bytes[10] ?? 0) & 0x80) at += 3 * 2 ** (((bytes[10] ?? 0) & 7) + 1);

  let total = 0;
  while (at < bytes.length) {
    const block = bytes[at];
    if (block === 0x21) {
      // ⚠ A graphic-control extension carries the delay, in hundredths.
      if (bytes[at + 1] === 0xf9) total += bytes.readUInt16LE(at + 4);
      at += 2;
      while ((bytes[at] ?? 0) !== 0) at += (bytes[at] ?? 0) + 1;
      at += 1;
    } else if (block === 0x2c) {
      const flags = bytes[at + 9] ?? 0;
      at += 10;
      if (flags & 0x80) at += 3 * 2 ** ((flags & 7) + 1);
      at += 1;
      while (at < bytes.length && (bytes[at] ?? 0) !== 0) at += (bytes[at] ?? 0) + 1;
      at += 1;
    } else break;
  }
  return total * 10;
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
   * ⛔⛔ **THE LOGO PLAYS A WHOLE NUMBER OF TIMES.**
   *
   * ▶ Owner asked for *"like 3.5-4 seconds"*, and 3.9 s is two passes of a
   * 1.95 s animation. ⚠ The point is not the 3.9 — it is that the hold is a
   * MULTIPLE of the loop, so the splash never fades out half way through the
   * mark drawing itself. Replace the artwork and this fails until `PLAY_MS`
   * follows it.
   */
  it('⛔ holds for a whole number of loops of the artwork', () => {
    const loop = gifLoopMs();
    expect(loop, 'the GIF declares no frame delays').toBeGreaterThan(0);

    const play = tsConstant('PLAY_MS');
    expect(
      play % loop,
      `PLAY_MS is ${play} ms and one loop is ${loop} ms — the splash fades out ${play % loop} ms into a loop`,
    ).toBe(0);

    // ⚠ And it is the length that was actually asked for.
    expect(play).toBeGreaterThanOrEqual(3_500);
    expect(play).toBeLessThanOrEqual(4_000);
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
   * ⛔ **Reduced motion is a different picture, not a faster one.**
   *
   * ⚠ CSS cannot pause a GIF — `animation-play-state` does not reach an image's
   * own timeline — so the only honest answer is to swap the moving image for a
   * still. A stylesheet that merely shortened something would leave the logo
   * animating at somebody who asked for it not to.
   */
  it('⛔ swaps the animation for a still under reduced motion', () => {
    const block = /@media\s*\(prefers-reduced-motion:\s*reduce\)\s*\{([\s\S]*?)\n\}/.exec(CSS)?.[1];
    expect(block, 'window.css has no reduced-motion block').toBeDefined();
    expect(block, 'reduced motion still shows the GIF').toContain('splash-still.png');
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
