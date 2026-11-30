/**
 * ⛔⛔ **THE RELEASE APP, STILL WHILE IDLE, AND ITS INTRO TAKING NO MOUSE** — over CDP and the
 * platform, on a scratch profile.
 *
 * 1. **The intro takes no mouse** (TASK-679P, the owner, 2026-11-22: *"ensure that the mouse
 *    cursor doesn't change to the circle with the dot during the intro and that I can still
 *    click on other apps while the intro is going"*). While the intro plays: the window a click
 *    at the screen's centre reaches is not Wavelyne's, every window Wavelyne shows lets clicks
 *    through (`WS_EX_TRANSPARENT | WS_EX_LAYERED`), and the intro is on the screen (a picture of
 *    the screen is kept, `intro-screen.png`: a layered window that stopped drawing would pass the
 *    other two). `@shell.splash`.
 * 2. **Nothing moves while idle** (TASK-679O, the fleet's rule, 2026-11-22). After the first run
 *    is answered and the window has sat still: in every window, no animation running for ever,
 *    nothing animating out of sight, and no `requestAnimationFrame` caller over two seconds.
 *    `@shell.still-while-idle`. Freally File Manager's `scripts/idle-probe.mjs` is the
 *    reference.
 *
 * ⚠ The real pointer moving over a window wakes the fleet's cursor ring, which asks for frames
 * until it has caught up: a measurement the pointer moved through is taken again.
 *
 * Usage: node scripts/idle-probe.mjs [<out>] [--wait=<s>] [--port=<n>]
 */

import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './lib/files.mjs';
import { osWindows } from './lib/probe-os-window.mjs';
import { extendedStyle, passesClicks, windowAtCentre } from './lib/probe-screen.mjs';
import { checker, firstRun, freshProfile, mainWindow, pause } from './lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning } from './lib/shipped-app.mjs';

const argv = process.argv.slice(2);
const flag = (name) => argv.find((a) => a.startsWith(`--${name}=`))?.split('=')[1];
const OUT = argv.find((a) => !a.startsWith('--')) ?? join(ROOT, 'target', 'probe-runs', 'idle');
const WAIT_S = Number(flag('wait') ?? 15);
const PORT = Number(flag('port') ?? 9251);
const BOOT_MS = 60_000;
const PROFILE = join(OUT, 'profile');

/** Every animation running in the page, and every caller of a frame over two seconds. */
function measure(page) {
  return page.evaluate(async () => {
    const shown = (el) =>
      !!el?.checkVisibility?.({ visibilityProperty: true, opacityProperty: true });
    const animations = globalThis.document
      .getAnimations()
      .filter((a) => a.playState === 'running')
      .map((a) => {
        const target = a.effect?.target ?? null;
        const where = target
          ? `${target.tagName?.toLowerCase()}${target.id ? '#' + target.id : ''}.${String(
              target.className?.baseVal ?? target.className ?? '',
            )
              .split(' ')
              .slice(0, 3)
              .join('.')}`
          : '?';
        return {
          name: String(a.animationName ?? a.transitionProperty ?? a.id ?? a.constructor.name),
          where,
          endless: a.effect?.getTiming().iterations === Infinity,
          seen: shown(target),
        };
      });
    const callers = new Map();
    const original = globalThis.requestAnimationFrame;
    let moved = 0;
    const onMove = () => {
      moved += 1;
    };
    globalThis.addEventListener('pointermove', onMove, true);
    globalThis.requestAnimationFrame = (callback) => {
      const stack = (new Error().stack ?? '')
        .split('\n')
        .slice(2, 5)
        .map((line) => line.trim())
        .join(' ← ');
      callers.set(stack, (callers.get(stack) ?? 0) + 1);
      return original.call(globalThis, callback);
    };
    await new Promise((settle) => setTimeout(settle, 2000));
    globalThis.requestAnimationFrame = original;
    globalThis.removeEventListener('pointermove', onMove, true);
    return { animations, frames: [...callers.entries()], moved };
  });
}

async function main() {
  if (process.platform !== 'win32') {
    console.log('SKIPPED  the release app is Windows-only here (WebView2 over CDP, user32)');
    return 0;
  }
  if (wavelyneIsRunning()) {
    console.error('⛔ an Wavelyne is open: close it first (a launch would reach its profile)');
    return 1;
  }
  mkdirSync(OUT, { recursive: true });
  freshProfile(PROFILE, join(OUT, '.idle-probe-profile'), 'scripts/idle-probe.mjs');
  const { results, check } = checker();

  // ⚠ Muted by its own switch, never by Windows' mixer: a mute there is kept against WebView2's
  // shared runtime and silences every Freally intro (the fleet's rule).
  const { page, child, kill } = await driveShippedApp(PORT, {
    profile: PROFILE,
    readySelector: null,
    browserArgs: ['--mute-audio'],
  });
  try {
    // ── 1. The intro takes no mouse ────────────────────────────────────────────────────────
    const context = page.context();
    const deadline = Date.now() + 20_000;
    let splash;
    while (splash === undefined && Date.now() < deadline) {
      splash = context.pages().find((p) => p.url().includes('splash'));
      if (splash === undefined) await pause(100);
    }
    if (splash === undefined) {
      check('@shell.splash the intro played', false, 'no splash page within 20 s');
    } else {
      await splash.waitForSelector('.wavelyne-splash-stage[data-playing="true"]', {
        timeout: 15_000,
      });
      await pause(1500);
      const picture = join(OUT, 'intro-screen.png');
      const at = windowAtCentre(picture);
      const ours = osWindows(child.pid);
      const styles = ours.map((w) => ({ ...w, exStyle: extendedStyle(w.handle) }));
      const stillPlaying = !splash.isClosed();
      check('@shell.splash the intro was playing when the screen was read', stillPlaying);
      check(
        '@shell.splash a click at the screen’s centre reaches the window beneath, not the intro',
        at !== null && at.pid !== child.pid,
        at === null ? 'not read' : `pid ${at.pid} (${at.className}); Wavelyne is ${child.pid}`,
      );
      check(
        '@shell.splash every window Wavelyne shows during the intro lets clicks through',
        styles.length > 0 && styles.every((w) => passesClicks(w.exStyle)),
        styles
          .map(
            (w) =>
              `${w.handle} ${w.frame.width}x${w.frame.height} ex=0x${(w.exStyle ?? 0).toString(16)}`,
          )
          .join('; '),
      );
      console.log(`  the screen during the intro: ${picture} (look: the intro must be on it)`);
    }

    // ── 2. Nothing moves while idle ────────────────────────────────────────────────────────
    const win = await mainWindow(page, BOOT_MS);
    const over = await firstRun(win, BOOT_MS);
    if (over.length > 0) console.log(`  ⚠ still over the window: ${over.join(', ')}`);
    console.log(`  idle for ${WAIT_S} s…`);
    await pause(WAIT_S * 1000);
    for (const each of context.pages().filter((p) => !p.isClosed())) {
      const label = each.url().replace(/^https?:\/\/[^/]+/, '') || each.url();
      let found = await measure(each);
      for (let again = 0; found.moved > 0 && again < 3; again += 1) {
        console.log(`  the pointer moved over ${label}: measured again`);
        await pause(3000);
        found = await measure(each);
      }
      for (const a of found.animations) {
        console.log(
          `    ${a.name} on ${a.where}${a.endless ? ' (for ever)' : ''}${a.seen ? '' : ' (out of sight)'}`,
        );
      }
      for (const [stack, n] of found.frames) console.log(`    ${n}× frame  ${stack}`);
      check(
        `@shell.still-while-idle ${label}: no animation runs for ever`,
        found.animations.every((a) => !a.endless),
      );
      check(
        `@shell.still-while-idle ${label}: nothing animates out of sight`,
        found.animations.every((a) => a.seen),
      );
      check(
        `@shell.still-while-idle ${label}: no frame asked for over two idle seconds`,
        found.frames.length === 0 && found.moved === 0,
        found.moved > 0
          ? 'the pointer kept moving over the window'
          : `${found.frames.length} caller(s)`,
      );
    }
  } finally {
    kill();
  }
  const failed = results.filter((r) => !r.ok).length;
  console.log(`\n${results.length - failed} of ${results.length} PASS`);
  return failed === 0 ? 0 : 1;
}

process.exitCode = await main();
