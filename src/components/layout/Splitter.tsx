/**
 * A draggable, **keyboard-operable** boundary between two regions.
 *
 * ⛔ **Keyboard first.** A splitter you can only drag is a layout a keyboard
 * user cannot change, and Wavelyne's accessibility commitment is *full* keyboard
 * operation rather than most of it. Arrow keys move by 8 px, `Home` collapses,
 * `End` restores — the roadmap's own contract for TASK-018.
 *
 * ⚠ **`role="separator"` with `aria-valuenow`.** A separator that is focusable
 * is announced as adjustable and screen readers offer the arrow keys for it;
 * a bare `<div>` with a grab cursor is announced as nothing at all.
 *
 * ⚠ **Pointer capture, not `document` listeners.** Capturing the pointer means
 * the drag survives the cursor leaving the four-pixel target — which it does
 * immediately, because a drag is fast and the target is thin — and it means the
 * `pointerup` always arrives, even off-window. Hand-rolled
 * `mousemove`/`mouseup` on `document` is the version that leaves a splitter
 * stuck to the cursor when the pointer is released outside the window.
 */

import { useCallback, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { holdReflow, releaseReflow } from '../../lib/uiScale';
import { SPLIT_MAX, splitMin, type SplitId } from '../../state/preferences';
import { setPanelSize, usePanelSize } from '../../state/layout';

/** How far one arrow-key press moves the boundary. */
const KEYBOARD_STEP = 8;

/**
 * Is this element laid out right to left?
 *
 * ⚠ The computed value when the engine has one, and the nearest `dir`
 * attribute otherwise — `i18n/index.ts` sets it on `<html>`, and jsdom's
 * computed style does not inherit `direction`.
 */
function isRtl(element: Element): boolean {
  const computed = getComputedStyle(element).direction;
  if (computed === 'rtl') return true;
  return element.closest('[dir]')?.getAttribute('dir') === 'rtl';
}

export interface SplitterProps {
  /** Which stored size this boundary owns. */
  readonly id: SplitId;
  /** `vertical` moves left/right; `horizontal` moves up/down. */
  readonly orientation: 'vertical' | 'horizontal';
  /**
   * Which way the region grows relative to the boundary.
   *
   * ⚠ The left column grows as the pointer moves **right**; the right column
   * grows as it moves **left**. Getting this backwards makes a splitter that
   * runs away from the cursor, which reads as a broken drag rather than as an
   * inverted sign.
   */
  readonly grows: 'start' | 'end';
  /** The region's translated name, for the accessible label. */
  readonly label: string;
}

export function Splitter({ id, orientation, grows, label }: SplitterProps) {
  const { t } = useTranslation();
  const size = usePanelSize(id);
  const start = useRef<{ pointer: number; size: number; mirror: number } | null>(null);

  const axis = orientation === 'vertical' ? 'x' : 'y';
  const direction = grows === 'start' ? 1 : -1;

  /**
   * ⛔⛔ CRB9: **−1 for a VERTICAL boundary in a right-to-left layout.** The
   * frame's row is mirrored in Arabic, so the column that grows at the start
   * sits on the RIGHT, and a boundary dragged right takes width from it. The
   * maths assumed the start was on the left, and the splitter ran away from the
   * cursor. ⚠ A horizontal boundary is never mirrored: up is up in every script.
   */
  const mirrorOf = useCallback(
    (element: Element) => (orientation === 'vertical' && isRtl(element) ? -1 : 1),
    [orientation],
  );

  const onPointerDown = useCallback(
    (event: React.PointerEvent<HTMLDivElement>) => {
      if (event.button !== 0) return;
      event.preventDefault();
      start.current = {
        pointer: axis === 'x' ? event.clientX : event.clientY,
        size,
        mirror: mirrorOf(event.currentTarget),
      };
      event.currentTarget.setPointerCapture(event.pointerId);
      // ⛔ § F-35: "never reflow mid-drag". `uiScale` holds its recomputation
      // until every drag is up — a knob's included — so a control under the hand
      // cannot jump because the window changed shape.
      holdReflow('splitter');
    },
    [axis, mirrorOf, size],
  );

  const onPointerMove = useCallback(
    (event: React.PointerEvent<HTMLDivElement>) => {
      const from = start.current;
      if (from === null) return;
      const now = axis === 'x' ? event.clientX : event.clientY;
      setPanelSize(id, from.size + (now - from.pointer) * direction * from.mirror);
    },
    [axis, direction, id],
  );

  const endDrag = useCallback((event: React.PointerEvent<HTMLDivElement>) => {
    start.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    releaseReflow();
  }, []);

  const onKeyDown = useCallback(
    (event: React.KeyboardEvent<HTMLDivElement>) => {
      const grow = orientation === 'vertical' ? 'ArrowRight' : 'ArrowDown';
      const shrink = orientation === 'vertical' ? 'ArrowLeft' : 'ArrowUp';

      if (event.key === grow || event.key === shrink) {
        event.preventDefault();
        const step = event.key === grow ? KEYBOARD_STEP : -KEYBOARD_STEP;
        // ⛔ CRB9: `→` moves the boundary right in Arabic too — mirrored.
        setPanelSize(id, size + step * direction * mirrorOf(event.currentTarget));
        return;
      }
      // ⚠ `Home` collapses to the minimum rather than to zero: a region dragged
      // to nothing has no handle left to drag back, and `End` has to have
      // something to restore from.
      if (event.key === 'Home') {
        event.preventDefault();
        setPanelSize(id, splitMin(id));
        return;
      }
      if (event.key === 'End') {
        event.preventDefault();
        setPanelSize(id, SPLIT_MAX);
      }
    },
    [direction, id, mirrorOf, orientation, size],
  );

  return (
    <div
      role="separator"
      tabIndex={0}
      aria-orientation={orientation}
      aria-label={t('splitter.resize', { region: label })}
      aria-valuenow={Math.round(size)}
      aria-valuemin={splitMin(id)}
      aria-valuemax={SPLIT_MAX}
      // ⛔ **The hint is where the keyboard gesture is discoverable at all.**
      // `role="separator"` with `aria-valuenow` tells a screen reader that arrow
      // keys work; nothing tells a sighted user, because a 6 px hairline has
      // nowhere to write it. The strip at the bottom of the window does.
      data-hint={t('hints.splitter', { region: label })}
      data-testid={`splitter-${id}`}
      data-orientation={orientation}
      className="wavelyne-splitter"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onKeyDown={onKeyDown}
    />
  );
}
