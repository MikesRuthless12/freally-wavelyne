/**
 * ⛔⛔ **THE BROWSER'S OWN MENU, REFUSED FOR A RIGHT-DRAG** — R5C-9, M3's
 * closeout round five (2026-10-31).
 *
 * ▶ The Pattern Rack's steps and the drum grid erase with the right button, and
 * each refused the context menu only over itself. A right-drag let go anywhere
 * else opened WebView2's own menu — Back, Refresh, Print — over the work.
 *
 * ⚠ **While the button is held, every menu is refused, wherever it opens; and
 * the one the release brings** — Windows sends it AFTER the button comes up
 * (Linux and macOS at the press, which the held half takes). ⚠ Then the window
 * is the page's again: the guard goes with that menu, or with the next press of
 * any button, whichever comes first — so a later right-click is never refused.
 *
 * ⛔⛔ **Refused means refused to the page too** — R6C-2, M3's closeout round
 * six (2026-10-31). ▶ Only the browser's menu was refused: the event went on,
 * and React's handler under the pointer ran. A right-drag let go over an
 * Explorer root forgot the folder; over the timeline it opened the clip menu;
 * over a browser row, *Import as parts*. ⚠ Stopped at the window, in capture:
 * React 19 listens on its root container, which the event reaches after.
 *
 * ⛔⛔ **And the release's menu is waited for only a moment** — R6C-3, the same
 * round. ▶ It may never come — Linux and macOS sent theirs at the press, and on
 * Windows a button let go outside the window brings none — and the guard
 * waited for it until the next press of a button, refusing the keyboard's menu
 * meanwhile (the Menu key, Shift+F10, the rename field's own Cut, Copy and
 * Paste). ⚠ Windows sends it in the same turn as the button coming up, so the
 * guard goes after [`RELEASE_MENU_MS`], or at the first key pressed.
 */

/**
 * ⚠ How long after the release its menu is still waited for. Windows sends it
 * in the same turn as the button coming up; this is only the margin.
 */
export const RELEASE_MENU_MS = 300;

/** One right-drag's guard. */
export interface HeldMenu {
  /** The button came up: refuse the release's own menu, then stand down. */
  readonly release: () => void;
  /** Stand down now — the surface is going. */
  readonly stop: () => void;
}

/** ⛔ Refuses the browser's own menu from now until the right-drag is over. */
export function holdMenu(): HeldMenu {
  let released = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stop = (): void => {
    clearTimeout(timer);
    window.removeEventListener('contextmenu', refuse, true);
    window.removeEventListener('pointerdown', stop, true);
    window.removeEventListener('keydown', stop, true);
  };
  function refuse(event: Event): void {
    event.preventDefault();
    // ⛔ R6C-2: and the page's own handlers never hear it.
    event.stopPropagation();
    if (released) stop();
  }
  window.addEventListener('contextmenu', refuse, true);
  return {
    release: () => {
      if (released) return;
      released = true;
      window.addEventListener('pointerdown', stop, true);
      // ⛔ R6C-3: a key's own menu is the page's, and so is any menu a moment on.
      window.addEventListener('keydown', stop, true);
      timer = setTimeout(stop, RELEASE_MENU_MS);
    },
    stop,
  };
}
