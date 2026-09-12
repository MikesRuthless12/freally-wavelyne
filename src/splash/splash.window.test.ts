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
// ⛔ TASK-134A: macOS draws this splash natively, so it is a FOURTH file
// holding the same two numbers — and the one nobody on Windows or Linux can
// see go wrong.
const SPLASH_MACOS_RS = readFileSync(
  join(__dirname, '..', '..', 'src-tauri', 'src', 'splash_macos.rs'),
  'utf8',
);

/** A `--name: 1234ms` duration from the stylesheet, in milliseconds. */
function cssDuration(name: string): number {
  const found = new RegExp(`--${name}:\\s*(\\d+)ms`).exec(CSS);
  expect(found, `window.css declares no --${name}`).not.toBeNull();
  return Number(found?.[1]);
}

/**
 * `rust` with its `//` comments stripped out.
 *
 * ⛔⛔ **A COMMENT MUST NOT BE ABLE TO ANSWER A GATE, IN EITHER DIRECTION.** The
 * assertion below searches a function body for a constant's name, and the first
 * thing it found was the sentence *explaining* why that constant is not used
 * there — so a correct implementation failed on its own documentation. The same
 * shape passes falsely just as easily: `// see load_device(` satisfies a
 * `contains('load_device(')` check in `one_door_to_a_plugin.rs`.
 *
 * ⚠ Quote-aware, so a `//` inside a string literal is left alone. Block
 * comments are not handled because this project's Rust uses none; a `/*` here
 * would be left in place rather than silently half-removed.
 */
function withoutComments(rust: string): string {
  return rust
    .split('\n')
    .map((line) => {
      let quoted = false;
      for (let at = 0; at < line.length - 1; at += 1) {
        if (line[at] === '"' && line[at - 1] !== '\\') {
          quoted = !quoted;
        } else if (!quoted && line[at] === '/' && line[at + 1] === '/') {
          return line.slice(0, at);
        }
      }
      return line;
    })
    .join('\n');
}

/** A `pub const NAME: u64 = 1234;` from the native macOS splash. */
function macConstant(name: string): number {
  const found = new RegExp(`pub const ${name}: u64 = (\\d+);`).exec(SPLASH_MACOS_RS);
  expect(found, `splash_macos.rs declares no ${name}`).not.toBeNull();
  return Number(found?.[1]);
}

/**
 * One `const NAME: u64 = <sum of literals>;` out of `src-tauri/src/main.rs`.
 *
 * ⚠ **It evaluates the sum**, because `SPLASH_MS` is written `2520 + 420` — the
 * jump and its fade, kept visible rather than collapsed to one number. A reader
 * that only took the first literal would have silently compared 2520 against
 * 2940 and passed.
 */
function rustConstant(name: string): number {
  const source = readFileSync(join(__dirname, '..', '..', 'src-tauri', 'src', 'main.rs'), 'utf8');
  const found = new RegExp(`const ${name}: u64 = ([0-9+ ]+);`).exec(source);
  expect(found, `main.rs declares no ${name}`).not.toBeNull();
  return String(found?.[1])
    .split('+')
    .reduce((total, part) => total + Number(part.trim()), 0);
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

  it('⛔⛔ the NATIVE macOS splash runs the same schedule as the webview one', () => {
    // ⛔⛔ **TASK-134A MADE THIS A FOURTH FILE HOLDING THE SAME TWO NUMBERS.**
    //
    // ▶ macOS no longer uses the webview splash at all — `splash_macos.rs` opens
    // a transparent `NSWindow` and runs the leap in Core Animation, which is
    // what let `macos-private-api` go. ⚠ So the hold and the jump now exist
    // twice: once in `window.css` for Windows and Linux, once in Rust for macOS.
    //
    // ⛔ **Nobody in this project can see the macOS one.** There is no macOS CI
    // job without a manual dispatch, and a transparent window over a desktop is
    // not something a headless runner can photograph. If the two drift, the
    // splash is a different length on a Mac and the only person who would ever
    // find out is a tester — which is precisely the failure this file was
    // written to make impossible for the other three.
    expect(macConstant('LEAP_HOLD_MS')).toBe(cssDuration('leap-hold'));
    expect(macConstant('LEAP_DURATION_MS')).toBe(cssDuration('leap-duration'));

    // ⛔⛔ **AND THE FADE, WHICH ON macOS IS ALSO THE HAND-OFF CLOCK.**
    //
    // ▶ The native splash had no fade at all: the figure stood at full strength
    // and then ceased to exist. ⚠ Worse than cosmetic — `main.rs` closes that
    // window on `SPLASH_MS`, which *includes* these 420 ms, so without the fade
    // the schedule and the picture disagreed by the length of the fade on every
    // Mac launch.
    expect(macConstant('LEAVE_MS')).toBe(cssDuration('leave-duration'));

    // ⛔⛔ **THE WHOLE SCHEDULE, ADDED UP, IS THE ONE `main.rs` WAITS OUT.**
    //
    // ▶ This is the assertion that would have caught the real bug. The three
    // constants above each matched the stylesheet — and macOS still showed the
    // application 6.94 s after launch, because `main.rs` added
    // `SPLASH_GRACE_MS` to a platform that has no page to wait for. Pinning the
    // parts and not the total is how a gate stays green over a splash that is
    // more than twice as long as it should be.
    expect(
      macConstant('LEAP_HOLD_MS') + macConstant('LEAP_DURATION_MS') + macConstant('LEAVE_MS'),
    ).toBe(rustConstant('SPLASH_MS'));
  });

  it('⛔⛔ macOS hands over on the ANIMATION, never on the page watchdog', () => {
    // ⛔⛔ **THIS IS THE ASSERTION THE SHIPPED BUG NEEDED, AND THE ONE ABOVE IS
    // NOT IT.** Every constant matched the stylesheet and macOS still sat on a
    // frozen splash for 6.94 s, because the *caller* picked the wrong delay:
    // `SPLASH_MS + SPLASH_GRACE_MS`, on the one platform with no page.
    //
    // ▶ `SPLASH_GRACE_MS` exists for a splash *document* that threw before
    // calling `splash_finished`. The native splash is not a document — nothing
    // will ever call it — so on macOS the timer is not a safety net behind
    // something, it IS the hand-off, and a grace period on it is pure delay the
    // producer watches on every single launch.
    //
    // ⚠ Read out of the macOS arm's own body rather than the whole file: the
    // webview arm must keep using the grace period, so a file-wide search for
    // the name would have to pass either way and would prove nothing.
    const MAIN_RS = readFileSync(
      join(__dirname, '..', '..', 'src-tauri', 'src', 'main.rs'),
      'utf8',
    );
    const opens =
      /#\[cfg\(target_os = "macos"\)\]\nfn open_splash\([^)]*\)[^{]*\{([\s\S]*?)\n\}\n/.exec(
        MAIN_RS,
      );
    expect(opens, 'main.rs has no #[cfg(target_os = "macos")] fn open_splash').not.toBeNull();
    // ⚠ Comments stripped first — see `withoutComments`. The note in that body
    // explaining why the grace period does NOT belong there would otherwise fail
    // this assertion, which is the gate marking a correct implementation wrong.
    const body = withoutComments(String(opens?.[1]));

    expect(body).toContain('Some(SPLASH_MS)');
    expect(
      body,
      'the macOS hand-off must not wait out the page watchdog — there is no page',
    ).not.toContain('SPLASH_GRACE_MS');

    // ⛔ And the webview arm must still have it, or this gate would pass just as
    // happily over a build that had deleted the safety net entirely.
    const webview =
      /#\[cfg\(not\(target_os = "macos"\)\)\]\nfn open_splash\([^)]*\)[^{]*\{([\s\S]*?)\n\}\n/.exec(
        MAIN_RS,
      );
    expect(webview, 'main.rs has no non-macOS fn open_splash').not.toBeNull();
    expect(withoutComments(String(webview?.[1]))).toContain('SPLASH_GRACE_MS');
  });

  it('⛔ the private macOS API is gone and stays gone', () => {
    // ⛔ TASK-134A. `_setDrawsBackground` on `WKWebView` is a call Apple can
    // remove in a point release; if it went while the beta was in testers'
    // hands, every Mac would paint an opaque rectangle over the desktop.
    //
    // ⚠ **Both halves, because either one alone brings it back.** The Cargo
    // feature is what links it; the config flag is what asks Tauri to use it.
    const cargo = readFileSync(join(__dirname, '..', '..', 'src-tauri', 'Cargo.toml'), 'utf8');
    const config = readFileSync(
      join(__dirname, '..', '..', 'src-tauri', 'tauri.conf.json'),
      'utf8',
    );
    // ⚠ Matched outside comments: the manifest explains at length why the
    // feature was removed, and a gate that its own explanation fails is a gate
    // somebody deletes the explanation to satisfy.
    const cargoCode = cargo
      .split(/\r?\n/)
      .filter((line) => !line.trimStart().startsWith('#'))
      .join('\n');
    expect(cargoCode, 'src-tauri/Cargo.toml asks for macos-private-api again').not.toMatch(
      /macos-private-api/,
    );
    // ⚠ Typed rather than left as `any`: `no-unsafe-member-access` is on, and
    // a silent `any` here would also mean a renamed field read as `undefined`
    // and passed — which is the assertion going green over the thing it
    // exists to catch.
    const parsed = JSON.parse(config) as { app: { macOSPrivateApi?: boolean } };
    expect(parsed.app.macOSPrivateApi).toBeUndefined();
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
