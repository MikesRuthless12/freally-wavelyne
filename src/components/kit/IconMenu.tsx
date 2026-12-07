/**
 * ⛔ **AN ICON THAT OPENS ITS MENU** — TASK-437B/437G (the editor's Stretch,
 * Arpeggiate, Strum, Chop and Chord; a panel's overflow). An icon button with
 * `aria-haspopup="menu"`, opening `role="menu"` in a floating layer — a menu,
 * not a listbox, because each item ACTS rather than chooses.
 *
 * ⚠ The keyboard: Enter, Space or ArrowDown opens on the first item, ArrowUp on
 * the last (the first and the last that can act); the arrows, Home and End move;
 * Enter or Space acts and closes; Escape closes and gives focus back to the icon;
 * Tab closes from the icon's place; a press outside closes; and the keys the menu
 * answers never reach the page's shortcuts. ⛔ A disabled item takes no press
 * (TASK-430A).
 */

import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

import type { GlyphName } from '../glyphs/geometry';
import { Face } from './IconButton';
import { anchorMoved, edge, nextEnabled, pageIsRtl, place, tipOf } from './layer';

export interface MenuItem {
  readonly id: string;
  readonly label: string;
  readonly shortcut?: string;
  readonly disabled?: boolean;
  readonly onSelect: () => void;
}

export function IconMenu({
  label,
  shortcut,
  glyph,
  icon,
  items,
  disabled = false,
  disabledReason,
  size = 'md',
  testId,
}: {
  label: string;
  shortcut?: string;
  glyph?: GlyphName;
  icon?: ReactNode;
  items: readonly MenuItem[];
  disabled?: boolean;
  disabledReason?: string;
  size?: 'md' | 'sm';
  testId?: string;
}) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);
  const button = useRef<HTMLButtonElement | null>(null);
  const menu = useRef<HTMLUListElement | null>(null);
  /** Where the icon stood when the menu was placed: a scroll that leaves it there moved nothing. */
  const stood = useRef<{ top: number; left: number } | null>(null);
  const disabledRows = items.map((item) => item.disabled === true);

  const close = (refocus: boolean) => {
    setOpen(false);
    setAt(null);
    if (refocus) button.current?.focus();
  };

  const step = (from: number, by: 1 | -1): number => nextEnabled(disabledRows, from, by);

  /** ⚠ Open on the first item that can act (`1`) or the last (`-1`) — none, when none can. */
  const openAt = (from: 1 | -1) => {
    setActive(edge(disabledRows, from));
    setOpen(true);
  };

  useLayoutEffect(() => {
    if (!open || button.current === null || menu.current === null) return;
    const size = menu.current.getBoundingClientRect();
    const from = button.current.getBoundingClientRect();
    stood.current = { top: from.top, left: from.left };
    const spot = place(
      from,
      { width: size.width, height: size.height },
      { width: window.innerWidth, height: window.innerHeight },
      { rtl: pageIsRtl() },
    );
    setAt({ left: spot.left, top: spot.top });
  }, [open]);

  // ⛔⛔ 488.2, as the dropdown's list: focused once shown — Chromium and WebKit refuse the focus
  // to a `visibility: hidden` element, so a menu focused as it was placed kept none.
  const placed = at !== null;
  useLayoutEffect(() => {
    if (open && placed) menu.current?.focus();
  }, [open, placed]);

  // ⛔ 488.2, as the dropdown's list: the active item kept in sight in a menu that scrolls.
  useLayoutEffect(() => {
    if (open && placed && active >= 0) {
      menu.current?.children[active]?.scrollIntoView?.({ block: 'nearest' });
    }
  }, [open, placed, active]);

  // ⚠ A press outside, the window resizing, or a scroll that moves the icon closes it — as the
  // dropdown's list: placed `fixed` from the icon, it would otherwise float where the icon was
  // (488.2). ⛔ VC-2 (488.2): only a scroll of the page or of a pane that HOLDS the icon — never
  // the menu's own, nor a pane beside it (the sheet reader following playback, a room chat's new
  // line), which moves nothing it is placed from.
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (target !== null && (menu.current?.contains(target) || button.current?.contains(target)))
        return;
      close(false);
    };
    const scroll = (event: Event) => {
      const { target } = event;
      const anchor = button.current;
      if (
        (target === window ||
          (target instanceof Node && anchor !== null && target.contains(anchor))) &&
        (anchor === null || anchorMoved(anchor, stood.current))
      )
        close(false);
    };
    const resize = () => {
      close(false);
    };
    document.addEventListener('pointerdown', outside, true);
    window.addEventListener('scroll', scroll, true);
    window.addEventListener('resize', resize);
    return () => {
      document.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('scroll', scroll, true);
      window.removeEventListener('resize', resize);
    };
  }, [open]);

  const act = (row: number) => {
    const item = items[row];
    if (item === undefined || item.disabled === true) return;
    close(true);
    item.onSelect();
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        className="wavelyne-kit-cap"
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? `${id}-menu` : undefined}
        data-tip={tipOf(label, disabled, disabledReason)}
        data-tip-key={shortcut}
        data-size={size}
        data-testid={testId}
        disabled={disabled}
        onClick={() => {
          if (disabled) return;
          if (open) close(false);
          else openAt(1);
        }}
        onKeyDown={(event) => {
          if (event.key === 'ArrowDown' || event.key === 'Enter' || event.key === ' ') {
            event.preventDefault();
            openAt(1);
          } else if (event.key === 'ArrowUp') {
            event.preventDefault();
            openAt(-1);
          }
        }}
      >
        <Face glyph={glyph} icon={icon} size={size} />
      </button>
      {open &&
        createPortal(
          <ul
            ref={menu}
            id={`${id}-menu`}
            role="menu"
            tabIndex={-1}
            aria-label={label}
            aria-activedescendant={active >= 0 ? `${id}-i${String(active)}` : undefined}
            className="wavelyne-kit-list"
            data-testid={testId === undefined ? undefined : `${testId}-menu`}
            style={at === null ? { visibility: 'hidden', left: 0, top: 0 } : at}
            onKeyDown={(event) => {
              // ⛔ 488.2, as the dropdown's list: a key the menu answers is the menu's (Space
              // acting never also plays the transport), and Tab leaves from the icon's place.
              const own = (): void => {
                event.preventDefault();
                event.stopPropagation();
              };
              switch (event.key) {
                case 'ArrowDown':
                  own();
                  setActive((was) => step(was, 1));
                  return;
                case 'ArrowUp':
                  own();
                  setActive((was) => step(was, -1));
                  return;
                case 'Home':
                  own();
                  setActive(edge(disabledRows, 1));
                  return;
                case 'End':
                  own();
                  setActive(edge(disabledRows, -1));
                  return;
                case 'Enter':
                case ' ':
                  own();
                  act(active);
                  return;
                case 'Escape':
                  own();
                  close(true);
                  return;
                case 'Tab':
                  close(true);
                  return;
                default:
                  // ⛔ 488.2: nor a key it does not answer (Delete, the arrows across) — only a
                  // Ctrl/⌘ chord goes on to the page, as the dropdown's list.
                  if (!event.ctrlKey && !event.metaKey) event.stopPropagation();
              }
            }}
          >
            {items.map((item, row) => (
              <li
                key={item.id}
                id={`${id}-i${String(row)}`}
                role="menuitem"
                className="wavelyne-kit-option"
                aria-disabled={item.disabled === true ? true : undefined}
                data-active={row === active}
                data-testid={testId === undefined ? undefined : `${testId}-${item.id}`}
                onPointerMove={() => {
                  if (item.disabled !== true) setActive(row);
                }}
                onClick={() => {
                  act(row);
                }}
              >
                {item.label}
                {item.shortcut !== undefined && (
                  <span className="wavelyne-kit-option-key">{item.shortcut}</span>
                )}
              </li>
            ))}
          </ul>,
          document.body,
        )}
    </>
  );
}
