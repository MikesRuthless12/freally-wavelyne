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
const MUSIC = JSON.parse(
  readFileSync(join(__dirname, '..', 'intro-kit', 'scene-wavelyne', 'music.json'), 'utf8'),
) as { bpm: number; leadInMs: number; endBeat: number };
const SOUND = readFileSync(join(__dirname, '..', 'intro-kit', 'scene-wavelyne', 'intro.wav'));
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

/** The sound's length, ms, read out of its WAV header (its `data` chunk over its byte rate). */
function soundMs(): number {
  let at = 12;
  let rate = 0;
  while (at < SOUND.length - 8) {
    const id = SOUND.toString('latin1', at, at + 4);
    const size = SOUND.readUInt32LE(at + 4);
    if (id === 'fmt ') rate = SOUND.readUInt32LE(at + 16);
    if (id === 'data') return (size / rate) * 1000;
    at += 8 + size + (size & 1);
  }
  return 0;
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
   * ⛔⛔ **THE INTRO PLAYS ITS WHOLE PHRASE, AND ITS SOUND COVERS IT** (the owner, 2026-11-17:
   * *"you can make the intro longer if you need to, no longer than 12 seconds though for like a 4
   * bar loop"*). `PLAY_MS` is the scene's own length (the lead-in, the bars and the last chord's
   * ring), measured from its music, so the window never fades half way through the phrase; and
   * the rendered sound lasts the play and the fade, so it never stops before the picture.
   */
  it('⛔ plays its whole phrase, under twelve seconds, and its sound lasts it out', () => {
    const play = tsConstant('PLAY_MS');
    expect(play).toBe(Math.round(MUSIC.leadInMs + (MUSIC.endBeat * 60000) / MUSIC.bpm));
    expect(play + tsConstant('LEAVE_MS')).toBeLessThanOrEqual(12_000);
    expect(soundMs()).toBeGreaterThanOrEqual(play + tsConstant('LEAVE_MS') - 5);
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
    expect(mac).not.toContain('Some(SPLASH_MS)');
  });

  /**
   * ⛔ **Reduced motion is a different picture, not a faster one:** the icon's own pose, still and
   * silent (no sound is played on that path), and the stage does not fade.
   */
  it('⛔ draws the still, silent, under reduced motion', () => {
    const block = /@media\s*\(prefers-reduced-motion:\s*reduce\)\s*\{([\s\S]*?)\n\}/.exec(CSS)?.[1];
    expect(block, 'window.css has no reduced-motion block').toBeDefined();
    expect(block).toContain('transition: none');
    const path =
      /if \(reduced \|\| engine === null\) \{([\s\S]*?)\n {4}\}/.exec(SPLASH_TSX)?.[1] ?? '';
    expect(path, 'the reduced path draws the still').toContain('engine?.still()');
    expect(path, 'the reduced path plays nothing').not.toContain('play(');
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
