/**
 * The splash window's own gate — § F-21, as amended by the owner on 2026-08-25.
 *
 * ⛔ **Three files hold the same two numbers and none of them can see the
 * others.** `window.css` runs the animation, `Leap.tsx` decides when to hand
 * back to the application, and `main.rs` arms a watchdog that force-closes the
 * window if the page never does. If they drift, the failure is silent and ugly:
 * the window closes mid-jump, or sits on its last frame, or the watchdog fires
 * over a splash that was still playing. Nothing else would notice.
 *
 * ⛔ **And it must paint no background of any colour.** That is the whole reason
 * this window exists rather than an overlay inside the application, so it is
 * asserted here as well as in the browser — a `background` added to any layer in
 * that stylesheet is a rectangle over the user's desktop.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import { stripComments } from '../styles/tokens.parse';

const CSS = stripComments(readFileSync(join(__dirname, 'window.css'), 'utf8'));
const LEAP_TSX = readFileSync(join(__dirname, 'Leap.tsx'), 'utf8');
const MAIN_RS = readFileSync(join(__dirname, '..', '..', 'src-tauri', 'src', 'main.rs'), 'utf8');

/** A `--name: 1234ms` duration from the stylesheet, in milliseconds. */
function cssDuration(name: string): number {
  const found = new RegExp(`--${name}:\\s*(\\d+)ms`).exec(CSS);
  expect(found, `window.css declares no --${name}`).not.toBeNull();
  return Number(found?.[1]);
}

/** A `const NAME = 1234;` from the splash component. */
function tsConstant(name: string): number {
  const found = new RegExp(`const ${name} = (\\d+);`).exec(LEAP_TSX);
  expect(found, `Leap.tsx declares no ${name}`).not.toBeNull();
  return Number(found?.[1]);
}

describe('the splash window keeps one schedule', () => {
  it('finds the numbers at all', () => {
    // ⛔ The canary. Without it a rename makes every comparison below compare
    // two `NaN`s, and the gate reports green for ever.
    expect(cssDuration('leap-duration')).toBeGreaterThan(0);
    expect(cssDuration('leap-hold')).toBeGreaterThan(0);
    expect(tsConstant('LEAP_MS')).toBeGreaterThan(0);
  });

  it('⛔ the hand-off waits for the hold AND the jump', () => {
    // ⚠ **Three numbers now, not two.** From 2026-08-25 the figure stands still
    // for `--leap-hold` before the leap runs, as an `animation-delay` — so the
    // animation is on screen for hold + duration, and a hand-off armed for the
    // duration alone closes the window that much early, in the middle of the
    // descent. That is exactly the failure this gate exists to catch, and it
    // would have shipped: the old assertion compared `LEAP_MS` to
    // `--leap-duration` and both were still 2200.
    expect(tsConstant('LEAP_MS')).toBe(cssDuration('leap-hold') + cssDuration('leap-duration'));
  });

  it('⛔ holds the figure still before it jumps, rather than easing into it', () => {
    // ⛔ Owner's rule: *"ensure that it is just in one spot before jumping into
    // the air"*. Two things make that true and both are asserted, because either
    // one alone leaves a visible snap.
    //
    //   1. The delay is applied to **both** animated layers. Delaying the scale
    //      and not the arc would hold the figure at its opening size while it
    //      climbed, which is a worse artefact than the one being fixed.
    expect(
      // ⚠ The two jump tracks by name, not `wavelyne-leap[\w-]*` — that also
      // matched `wavelyne-leap-out`, the exit fade, which is a different
      // animation on a different element and correctly has no hold.
      [...CSS.matchAll(/animation:\s*(?:wavelyne-leap|wavelyne-leap-arc)\s[^;]*;/g)].map(
        (m) => m[0],
      ),
      'a leap animation runs without the hold delay',
    ).toEqual([
      expect.stringContaining('var(--leap-hold)'),
      expect.stringContaining('var(--leap-hold)'),
    ]);

    //   2. Both layers state the 0 % pose as their **static base**. The figure is
    //      painted before the animation is attached — `Leap.tsx` waits for
    //      `decode()` — and a base pose that differs from the first keyframe is
    //      the snap. ⚠ Without the `translate(-50%, -50%)` the image lays out
    //      with its top-left corner on the window centre, not its middle.
    expect(CSS, 'the arc has no resting pose').toMatch(
      /\.wavelyne-leap-arc\s*\{[^}]*transform:\s*translateY\(51%\)/,
    );
    expect(CSS, 'the figure has no resting pose').toMatch(
      /\.wavelyne-leap\s*\{[^}]*transform:\s*translate\(-50%,\s*-50%\)\s*scale\(0\.1333\)/,
    );
  });

  it('⛔ the fade lasts exactly as long as the stylesheet fades it', () => {
    expect(tsConstant('LEAVE_MS')).toBe(cssDuration('leave-duration'));
  });

  it("⛔ Rust's watchdog is armed for the whole sequence, not part of it", () => {
    // A watchdog that fires early kills the splash mid-jump — and it would do it
    // only on the machines slow enough to matter, which is the worst way to find
    // out about it.
    const found = /const SPLASH_MS: u64 = (\d+) \+ (\d+);/.exec(MAIN_RS);
    expect(found, 'main.rs declares no SPLASH_MS').not.toBeNull();
    expect(Number(found?.[1])).toBe(tsConstant('LEAP_MS'));
    expect(Number(found?.[2])).toBe(tsConstant('LEAVE_MS'));
  });

  it('⛔ Rust still waits past the end before forcing the hand-off', () => {
    const grace = /const SPLASH_GRACE_MS: u64 = (\d+);/.exec(MAIN_RS);
    expect(grace, 'main.rs declares no SPLASH_GRACE_MS').not.toBeNull();
    // ⚠ The grace is what makes the watchdog a safety net rather than a race.
    // Anything under a second and a slow first paint trips it.
    expect(Number(grace?.[1])).toBeGreaterThanOrEqual(1000);
  });

  it('⛔ paints no background but transparent, on any layer', () => {
    // ⛔ THE rule this window exists for. Every `background` in the file must be
    // the word `transparent`; a colour, a gradient or an image is a rectangle
    // painted over whatever the user has on screen behind the Wavelyne.
    const painted = [...CSS.matchAll(/background(?:-color)?:\s*([^;]+);/g)]
      .map((match) => match[1]?.trim() ?? '')
      .filter((value) => value !== 'transparent');
    expect(painted, `the splash window painted: ${painted.join(', ')}`).toEqual([]);
  });

  it('loads no design token, so the palette stays off the cold-start path', () => {
    // ⚠ This window is exempt from `tokens.defined.test.ts` precisely because it
    // does not use the system. The exemption has to stay true to stay honest.
    expect(CSS).not.toMatch(/var\(--color-/);
    expect(CSS).not.toMatch(/var\(--space-/);
    expect(CSS).not.toMatch(/var\(--duration-/);
  });

  it('⛔ offers nothing to skip it with', () => {
    // ⛔ Owner's rule: it is mandatory, so a button, a key listener or a click
    // handler in here would each be a way past it.
    //
    // ⚠ **Named events, not `addEventListener` outright.** The first version of
    // this forbade the method itself and went red on the `load`/`error`
    // listeners that start the jump once the artwork can paint — which are not a
    // way past anything. A gate that fails on the wrong thing gets loosened
    // until it fails on nothing.
    for (const input of ['keydown', 'keyup', 'keypress', 'pointerdown', 'mousedown', 'click']) {
      expect(LEAP_TSX, `listens for ${input}`).not.toContain(`'${input}'`);
    }
    expect(LEAP_TSX).not.toMatch(/<button/);
    expect(LEAP_TSX).not.toMatch(/onClick|onKeyDown|onPointerDown/);
  });
});
