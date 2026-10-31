/**
 * ⛔⛔ **THE RIGHT-CLICK MENU'S SHELL** — the clip's (`arrangement/ClipMenu.tsx`,
 * TASK-099A) and the explorer file's (`explorer/IntakeMenu.tsx`, TASK-362).
 * M2's `/simplify`, 2026-10-30: the second was the first's shell line for line.
 *
 * What every one of them does, whatever it offers:
 *
 * - ⛔ **Focus moves in**, so a keyboard reaches it at all. A menu a producer
 *   can see and cannot use is worse than none.
 * - ⚠ **It closes on Escape, on a press elsewhere and on choosing** — the
 *   choosing is the entry's own (`onClose`). A popup that only choosing can
 *   dismiss is a trap over the surface a producer is working on.
 * - ⚠ **`pointerdown`, not `click`**, for the press elsewhere: a click lands
 *   after the control it hit has already acted, so the menu would still be open
 *   over whatever the producer did next.
 * - ⛔⛔ **A right-click on it is swallowed**, so WebView2's own menu — *Reload*,
 *   *Inspect* — never opens over the session (`/code-review`, 2026-10-28;
 *   `convertwiring.test.tsx` holds it).
 * - ⛔⛔ **Placed by `left`/`top`, never `insetInlineStart`/`insetBlockStart`.**
 *   A client coordinate is physical, and the logical insets flip under
 *   `dir="rtl"` — in Arabic the menu was drawn on the far side of the window
 *   from the pointer (`/code-review`).
 *
 * ⚠ `portal` draws it on `document.body`: a panel that slides or pops out is a
 * transformed box, and a fixed menu inside one is placed against the panel
 * rather than the window.
 */

import { useEffect, useRef, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

import { useLayerEscape } from '../motion/useLayerEscape';

/** Where the menu was asked for, in client pixels. */
export interface MenuPoint {
  readonly x: number;
  readonly y: number;
}

interface Props {
  /** ⚠ Where it opens. A new target — a second right-click — takes focus again. */
  readonly target: MenuPoint;
  /** Its accessible name. */
  readonly label: string;
  readonly testId: string;
  /** ⚠ Called on Escape and on a press outside; each entry calls it on choosing. */
  readonly onClose: () => void;
  /** Drawn on `document.body` — see the module note. */
  readonly portal?: boolean;
  /** The entries: `role="menuitem"` buttons. */
  readonly children: ReactNode;
}

export function ContextMenu({ target, label, testId, onClose, portal = false, children }: Props) {
  const box = useRef<HTMLDivElement>(null);
  // ⛔ Esc is the menu's: it is the newest layer, so it closes before any
  // other, and the dispatcher never hears the key (`useLayerEscape`).
  useLayerEscape(onClose);

  useEffect(() => {
    box.current?.querySelector('button')?.focus();
  }, [target]);

  useEffect(() => {
    const onOutside = (event: PointerEvent): void => {
      if (box.current?.contains(event.target as Node) === true) return;
      onClose();
    };
    window.addEventListener('pointerdown', onOutside);
    return () => {
      window.removeEventListener('pointerdown', onOutside);
    };
  }, [target, onClose]);

  const menu = (
    <div
      ref={box}
      // ⚠ Glass, the Freally UI kit's, so every menu a producer right-clicks
      // for is one kind of thing.
      className="wavelyne-clip-menu"
      role="menu"
      aria-label={label}
      data-testid={testId}
      style={{ left: `${target.x}px`, top: `${target.y}px` }}
      onContextMenu={(event) => {
        event.preventDefault();
      }}
    >
      {children}
    </div>
  );
  return portal ? createPortal(menu, document.body) : menu;
}
