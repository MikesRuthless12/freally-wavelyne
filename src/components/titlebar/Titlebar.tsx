/**
 * The titlebar Ronin draws instead of the operating system's.
 *
 * `prd.md` § 8.2 lays out what eventually lives here — mark, panel buttons,
 * transport, master meter, − □ ✕. Phase 1 builds the frame and the two ends of
 * it; the transport and the meter arrive with the engine that can fill them,
 * because a transport that cannot play is a picture of a transport.
 *
 * ⛔ **THE DRAG REGION IS THE TITLEBAR MINUS THE INTERACTIVE CONTROLS.** This
 * is the classic bug in every custom titlebar ever written: the drag handler
 * goes on the bar, the buttons are inside the bar, and the OS move loop starts
 * on `mousedown` — so the click never completes and the close button does
 * nothing. It is not subtle once you see it and it is invisible until you try
 * to press something.
 *
 * ⚠ **Double-click maximises, and it has to be checked before the drag starts**
 * — once `start_dragging` hands the window to the OS, no second `mousedown`
 * ever reaches us. `MouseEvent.detail` is the click count and it is already
 * there on the first event of the pair.
 */

import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';

import { callBackend } from '../../lib/backend';

import { PanelButtons } from './PanelButtons';
import { WindowControls } from './WindowControls';

/**
 * Ronin's mark: a dark ground with one blade of light through it.
 *
 * ⛔ Drawn here, from the tokens, like `scripts/generate-icon.mjs` draws the
 * application icon from the same idea. Nothing traced, nothing borrowed
 * (Build Philosophy §12).
 */
function Mark() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <rect
        x="0.75"
        y="0.75"
        width="14.5"
        height="14.5"
        rx="3.5"
        fill="var(--color-surface-2)"
        stroke="var(--color-border)"
        strokeWidth="1.5"
      />
      {/* The blade: one stroke on the app's shared −22° axis. */}
      <line
        x1="3.5"
        y1="11.5"
        x2="12.5"
        y2="4.5"
        stroke="var(--blade)"
        strokeWidth="1.75"
        strokeLinecap="round"
      />
      <circle cx="4" cy="12" r="1.25" fill="var(--color-primary)" />
    </svg>
  );
}

/**
 * Did this press land on something that handles its own clicks?
 *
 * ⛔ The list is by role, not by tag name: a `<div role="slider">` in the
 * transport is as interactive as a `<button>`, and the drag region swallowing
 * it would be the same bug wearing different markup.
 */
function isInteractive(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return (
    target.closest(
      'button, a, input, select, textarea, [role="button"], [role="slider"], [role="menuitem"], [contenteditable="true"]',
    ) !== null
  );
}

export function Titlebar() {
  const { t } = useTranslation();

  const onPointerDown = useCallback((event: React.MouseEvent<HTMLElement>) => {
    // ⛔ Left button only. Starting the OS move loop on a right-click swallows
    // the system menu that Windows and most Linux window managers put there.
    if (event.button !== 0) return;
    if (isInteractive(event.target)) return;

    if (event.detail === 2) {
      // ⚠ Before the drag, never after — see the module comment.
      event.preventDefault();
      void callBackend('window_toggle_maximize');
      return;
    }
    void callBackend('window_start_drag');
  }, []);

  return (
    <header
      onMouseDown={onPointerDown}
      data-testid="titlebar"
      className="ronin-drag-region flex h-[var(--titlebar-height)] shrink-0 items-center gap-[var(--space-3)] border-b border-[var(--color-border)] bg-[var(--color-surface)] ps-[var(--space-3)]"
    >
      <span className="flex items-center gap-[var(--space-2)]">
        <Mark />
        <span
          className="text-[length:var(--text-small)] font-[family-name:var(--font-display)] text-[var(--color-text-2)]"
          data-testid="titlebar-wordmark"
        >
          {t('app.name')}
        </span>
      </span>

      {/* ⛔ `flex-1` and nothing else. This is the stretch that makes the bar
          meet the window's edge at every width — § F-35's "no fixed pixel width
          on anything that can be the last item in a row", applied to the gap
          rather than to an item. */}
      <span className="flex-1" aria-hidden="true" />

      <PanelButtons />

      <WindowControls />
    </header>
  );
}
