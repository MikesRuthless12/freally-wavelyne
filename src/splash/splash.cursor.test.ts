/**
 * ⛔⛔ **THE INTRO TAKES NO MOUSE** — TASK-679P, the owner, 2026-11-22.
 *
 * ▶ *"ensure that the mouse cursor doesn't change to the circle with the dot
 * during the intro and that I can still click on other apps while the intro is
 * going"*; *"ensure that it is a global rule for any and all apps from now on"*.
 *
 * ▶ What it replaced: the splash window covers the whole monitor, always on top,
 * and it took every click (`window.css` said so) while the fleet's ring was
 * drawn over it, so for the intro's 8.4 s nothing else on the screen could be
 * clicked and the pointer was the ring everywhere. (The ring had been mounted
 * here by `/code-review` on 2026-10-28, so the system's arrow would not show over
 * the splash; the window now takes no pointer at all, so the pointer over it is
 * the app beneath's own and there is no arrow of ours to hide.)
 *
 * ⚠ **The entry itself is imported and run**, with the kit, its stylesheet and
 * React's root standing in, so what it reaches is the assertion — a text search
 * would pass a mount reached some other way.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { reached, mountCursor } = vi.hoisted(() => {
  /** Each thing the entry reached, in the order it reached it. */
  const reached: string[] = [];
  return {
    reached,
    mountCursor: vi.fn((_options?: unknown) => {
      reached.push('mount');
      return () => undefined;
    }),
  };
});

vi.mock('../cursor-kit/cursor.js', () => ({ mountCursor }));

vi.mock('../cursor-kit/cursor.css', () => {
  reached.push('stylesheet');
  return {};
});

vi.mock('react-dom/client', () => ({
  createRoot: () => ({
    render: () => {
      reached.push('render');
    },
  }),
}));

// ⚠ The page is not under test, and the real one asks the backend for Reduce.
vi.mock('./Splash', () => ({ Splash: () => null }));

beforeEach(() => {
  document.body.innerHTML = '<div id="splash-root"></div>';
});

/** The body of the `open_splash` that Windows and Linux build, without its comments. */
function openSplashOffTheMac(): string {
  const main = readFileSync(join(__dirname, '..', '..', 'src-tauri', 'src', 'main.rs'), 'utf8');
  const start = main.indexOf('#[cfg(not(target_os = "macos"))]\nfn open_splash(');
  expect(start, 'main.rs has no open_splash for Windows and Linux').toBeGreaterThan(-1);
  const end = main.indexOf('\n}\n', start);
  return main
    .slice(start, end)
    .split('\n')
    .map((line) => line.replace(/\/\/.*$/, ''))
    .join('\n');
}

describe('the intro takes no mouse', () => {
  it('⛔⛔ its page mounts no cursor kit, so the pointer over it is never the ring', async () => {
    await import('./entry');

    expect(reached).toEqual(['render']);
    expect(mountCursor).not.toHaveBeenCalled();
  });

  it('⛔⛔ its window lets every click and move through, and never takes focus', () => {
    const body = openSplashOffTheMac();

    expect(body, 'the splash window ignores the cursor').toMatch(
      /\.set_ignore_cursor_events\(\s*true\s*\)/,
    );
    expect(body, 'the splash window never takes focus').toMatch(/\.focused\(\s*false\s*\)/);
  });

  it('⛔ a Mac’s native splash ignores the mouse too', () => {
    const mac = readFileSync(
      join(__dirname, '..', '..', 'src-tauri', 'src', 'splash_macos.rs'),
      'utf8',
    );
    expect(mac).toMatch(/setIgnoresMouseEvents\(\s*true\s*\)/);
  });
});
