/**
 * ⛔⛔ **ONE POPOVER MENU, USED BY ALL SIX** — the titlebar's menu bar.
 *
 * ▶ Wavelyne draws its own titlebar, so there is no OS menu bar to hang menus on.
 * `FileMenu` was the only one, and it grew its own open state, its own
 * `useModalKeys` binding and its own outside-press dismissal. Five more copies
 * of that is five more chances to make the mistake `SessionCard` made — calling
 * `useModalKeys` and never binding what it returns, so `Esc` does nothing and
 * `Tab` walks the chrome behind the surface.
 *
 * ⛔ **So the contract lives here, once.** A menu cannot be added without it.
 *
 * # ⛔⛔ WHY THE FOCUSED SURFACE IS REMEMBERED ON OPEN
 *
 * `useShortcuts` dispatches the editor gesture set by **focus**: the arrangement
 * moves clips, the piano roll moves notes, and which one answers is decided by
 * `document.activeElement`. ⚠ **Opening a menu moves focus to the menu.** An
 * item that asked the question at press time would therefore always find the
 * arrangement — so *Quantize* chosen while working in the piano roll would
 * silently quantise the wrong surface, with nothing to see.
 *
 * ▶ The surface is captured **as the menu opens**, before focus moves.
 */
import { useCallback, useEffect, useRef } from 'react';

import { useModalKeys } from '../motion/useModal';

import { rememberSurface } from './menuFocus';
import { closeMenus, hoverMenu, toggleMenu, useOpenMenu } from './openMenu';

interface MenuProps {
  /** Used for the test ids: `<id>-menu-button` and `<id>-menu`. */
  readonly id: string;
  /** The already-translated title. */
  readonly label: string;
  readonly hint?: string;
  /**
   * The items. `act` wraps a handler so the menu closes first — a menu that
   * stayed open over the thing it just did would cover the result.
   */
  readonly children: (act: (run: () => void) => () => void) => React.ReactNode;
}

export function Menu({ id, label, hint, children }: MenuProps) {
  // ⛔⛔ **THE BAR'S STATE, NOT THIS MENU'S.** ▶ Each menu used to hold its
  // own `useState`, which is why hovering could not open the next one: "open on
  // hover, but only if one already is" is a question about the BAR, and a menu
  // with private state cannot answer it. See `openMenu.ts`.
  const open = useOpenMenu((state) => state.id) === id;
  const close = useCallback(() => closeMenus(), []);

  // ⛔ Bound, both halves. See the header, and `SessionCard` for what happens
  // when the return value is discarded.
  const keys = useModalKeys<HTMLDivElement>(open, close);
  const button = useRef<HTMLButtonElement>(null);

  // ⚠ Dismissing by pressing outside is the one thing a popover needs that a
  // modal does not — a modal has a scrim to catch it.
  useEffect(() => {
    if (!open) return undefined;
    const onPointerDown = (event: PointerEvent) => {
      if (!(event.target instanceof Node)) return;
      if (keys.ref.current?.contains(event.target) === true) return;
      if (button.current?.contains(event.target) === true) return;
      close();
    };
    document.addEventListener('pointerdown', onPointerDown);
    return () => document.removeEventListener('pointerdown', onPointerDown);
  }, [open, close, keys.ref]);

  const act = useCallback(
    (run: () => void) => () => {
      close();
      run();
    },
    [close],
  );

  return (
    <div className="wavelyne-menu">
      <button
        ref={button}
        type="button"
        className="wavelyne-menu-button"
        aria-haspopup="menu"
        aria-expanded={open}
        data-hint={hint}
        data-testid={`${id}-menu-button`}
        onClick={() => {
          // ⛔ Before the press moves focus into the menu. See the header.
          if (!open) rememberSurface();
          toggleMenu(id);
        }}
        // ⛔⛔ **MOVE ALONG THE ROW AND THE MENUS FOLLOW.** ▶ Owner,
        // 2026-09-17: *"move the mouse to the left or right to the next menu and
        // it opens it up and the next one and the next one"*.
        //
        // ⚠ `hoverMenu` does nothing unless a menu is ALREADY open, so crossing
        // the titlebar on the way to the transport cannot drop a menu over the
        // arrangement. The first one still takes a press.
        //
        // ⚠ `onPointerEnter`, not `onMouseEnter`: a pen or a touch drag across
        // the bar is the same gesture and produces no mouse events.
        onPointerEnter={() => {
          if (!open) rememberSurface();
          hoverMenu(id);
        }}
      >
        {label}
      </button>

      {open && (
        <div
          className="wavelyne-menu-popover"
          role="menu"
          ref={keys.ref}
          onKeyDown={keys.onKeyDown}
          data-testid={`${id}-menu`}
        >
          {children(act)}
        </div>
      )}
    </div>
  );
}

/** One row of a menu. Kept here so every item is the same shape. */
export function MenuItem({
  onSelect,
  testId,
  disabled,
  children,
}: {
  readonly onSelect: () => void;
  readonly testId: string;
  readonly disabled?: boolean;
  readonly children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      role="menuitem"
      disabled={disabled}
      onClick={onSelect}
      data-testid={testId}
    >
      {children}
    </button>
  );
}
