/**
 * ⛔⛔ **THE RIGHT-DRAG'S MENU GUARD** — R5C-9, and what M3's closeout round six
 * (2026-10-31) found it still let through and still held on to.
 *
 * ⚠ Driven with real `contextmenu` events through the window, the way the
 * browser sends them, over a React handler mounted the way the app mounts its
 * own (`createRoot` on a container): React listens on that container, below
 * the window in capture order.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { holdMenu, type HeldMenu } from './heldMenu';

/** A menu the browser opens over `target` — the press's, the release's or the keyboard's. */
function menuOver(target: EventTarget = document.body): MouseEvent {
  const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
  target.dispatchEvent(event);
  return event;
}

describe('⛔⛔ the right-drag’s menu guard', () => {
  let guard: HeldMenu | undefined;
  afterEach(() => {
    guard?.stop();
    guard = undefined;
    vi.useRealTimers();
  });

  // ⛔ R6C-2. ▶ The guard only refused the browser's own menu: the event went
  // on to the page, so React's handler under the pointer still ran. A right-drag
  // erase let go over an Explorer root forgot the folder (`Browser.tsx`), over
  // the timeline opened the clip menu, over a browser row opened Import as parts.
  /** An Explorer root: a right-click on it forgets the folder. */
  function aFolderRoot(): { readonly root: HTMLElement; readonly forget: () => void } {
    const forget = vi.fn();
    render(
      <button
        type="button"
        data-testid="root"
        onContextMenu={(event) => {
          event.preventDefault();
          forget();
        }}
      >
        Samples
      </button>,
    );
    return { root: screen.getByTestId('root'), forget };
  }

  it('⛔⛔ the release’s menu reaches none of the page’s own handlers', () => {
    const { root, forget } = aFolderRoot();
    guard = holdMenu();
    guard.release();
    // ⚠ Windows: the menu after the button comes up, over wherever it came up.
    const opened = fireEvent.contextMenu(root);
    expect(opened, '⛔⛔ the browser’s own menu opened on the release').toBe(false);
    expect(
      forget,
      '⛔⛔ the right-drag let go over a folder root forgot the folder',
    ).not.toHaveBeenCalled();
    // ⚠ And the guard is gone with it: the next right-click is the page's.
    fireEvent.contextMenu(root);
    expect(forget, 'the guard outlived the release’s menu').toHaveBeenCalledTimes(1);
  });

  it('⛔⛔ the press’s menu, the button still held, reaches none of them either', () => {
    const { root, forget } = aFolderRoot();
    guard = holdMenu();
    // ⚠ Linux and macOS: the menu at the press.
    expect(menuOver(root).defaultPrevented, '⛔⛔ a menu opened during the drag').toBe(true);
    expect(
      forget,
      '⛔⛔ the press’s menu ran the handler under the pointer',
    ).not.toHaveBeenCalled();
  });

  // ⛔ R6C-3. ▶ Linux and macOS send the menu at the press, so the release
  // brings none (and on Windows neither does a button let go outside the
  // window): the guard stayed up until the next press of a button, and refused
  // the keyboard's menu — the Menu key, Shift+F10, the rename field's own Cut,
  // Copy and Paste.
  it('⛔⛔ a key pressed after the release stands the guard down: the keyboard’s menu opens', () => {
    guard = holdMenu();
    menuOver();
    guard.release();
    // ⚠ The Menu key (or Shift+F10): its keydown, then its menu — no press between.
    fireEvent.keyDown(document.body, { key: 'ContextMenu' });
    expect(menuOver().defaultPrevented, '⛔⛔ the keyboard’s menu was refused').toBe(false);
  });

  it('⛔⛔ a moment after the release, a menu that never came is no longer waited for', () => {
    vi.useFakeTimers();
    guard = holdMenu();
    menuOver();
    guard.release();
    vi.advanceTimersByTime(1000);
    expect(menuOver().defaultPrevented, '⛔⛔ a menu long after the right-drag was refused').toBe(
      false,
    );
  });

  it('⚠ while the button is held a key changes nothing: every menu is still refused', () => {
    guard = holdMenu();
    fireEvent.keyDown(document.body, { key: 'Shift' });
    expect(menuOver().defaultPrevented, 'a key during the drag let a menu through').toBe(true);
  });

  it('⚠ the release’s own menu, coming at once, is still refused', () => {
    vi.useFakeTimers();
    guard = holdMenu();
    guard.release();
    expect(menuOver().defaultPrevented, 'the release’s own menu opened').toBe(true);
    // ⚠ And only that one.
    expect(menuOver().defaultPrevented, 'the guard outlived the release’s menu').toBe(false);
  });
});
