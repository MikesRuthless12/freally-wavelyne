/**
 * ⛔⛔ **THE TOOLTIP — ON HOVER AND ON KEYBOARD FOCUS** — TASK-437B (the owner's
 * pick; `design-system/freally-wavelyne/MASTER.md`).
 *
 * Every icon-only control says its name, and its shortcut where it has one
 * (*Quantize · Q*), through `data-tip` and `data-tip-key` on the control. ONE
 * layer for the whole window reads them: shown after 400 ms under the pointer,
 * or at once when the keyboard brings focus there; Escape dismisses it.
 *
 * ⚠ **Keyboard focus is told by the press, never by `:focus-visible` in a focus
 * handler** (the fleet's WebKit rule): a key press marks the next focus as the
 * keyboard's, a pointer press as the pointer's.
 * ⚠ A disabled control still shows its tip (Chromium hands it `pointerover`),
 * which is where *why it is disabled* is said.
 */

import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import { pageIsRtl, place } from './layer';

/** How long the pointer rests before a tip shows. */
export const TIP_DELAY_MS = 400;

interface Shown {
  readonly text: string;
  readonly key: string | null;
  readonly anchor: Element;
}

/** The control a tip belongs to, from anything inside it. */
function tipped(target: EventTarget | null): Element | null {
  return target instanceof Element ? target.closest('[data-tip]') : null;
}

export function TooltipLayer() {
  const [shown, setShown] = useState<Shown | null>(null);
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const keyboard = useRef(false);
  const tip = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const show = (anchor: Element) => {
      const text = anchor.getAttribute('data-tip');
      if (text === null || text === '') return;
      setShown({ text, key: anchor.getAttribute('data-tip-key'), anchor });
    };
    const hide = () => {
      window.clearTimeout(timer.current);
      setShown(null);
      setAt(null);
    };
    const over = (event: PointerEvent) => {
      const anchor = tipped(event.target);
      window.clearTimeout(timer.current);
      if (anchor === null) {
        setShown((was) => (was !== null && document.activeElement === was.anchor ? was : null));
        return;
      }
      timer.current = window.setTimeout(() => {
        show(anchor);
      }, TIP_DELAY_MS);
    };
    const keydown = (event: KeyboardEvent) => {
      keyboard.current = true;
      if (event.key === 'Escape') hide();
    };
    const pointerdown = () => {
      keyboard.current = false;
      hide();
    };
    const focusin = (event: FocusEvent) => {
      const anchor = tipped(event.target);
      if (anchor !== null && keyboard.current) show(anchor);
    };
    const focusout = () => {
      setShown((was) => (was !== null && was.anchor.matches(':hover') ? was : null));
    };
    document.addEventListener('pointerover', over);
    document.addEventListener('keydown', keydown, true);
    document.addEventListener('pointerdown', pointerdown, true);
    document.addEventListener('focusin', focusin);
    document.addEventListener('focusout', focusout);
    window.addEventListener('blur', hide);
    window.addEventListener('scroll', hide, true);
    return () => {
      window.clearTimeout(timer.current);
      document.removeEventListener('pointerover', over);
      document.removeEventListener('keydown', keydown, true);
      document.removeEventListener('pointerdown', pointerdown, true);
      document.removeEventListener('focusin', focusin);
      document.removeEventListener('focusout', focusout);
      window.removeEventListener('blur', hide);
      window.removeEventListener('scroll', hide, true);
    };
  }, []);

  // ⚠ Placed once drawn, so its real size decides above or below.
  useEffect(() => {
    if (shown === null || tip.current === null) return;
    const size = tip.current.getBoundingClientRect();
    const spot = place(
      shown.anchor.getBoundingClientRect(),
      { width: size.width, height: size.height },
      { width: window.innerWidth, height: window.innerHeight },
      { gap: 6, rtl: pageIsRtl() },
    );
    setAt({ left: spot.left, top: spot.top });
  }, [shown]);

  if (shown === null) return null;
  return createPortal(
    <div
      ref={tip}
      className="wavelyne-kit-tip"
      role="tooltip"
      data-testid="kit-tooltip"
      style={at === null ? { visibility: 'hidden', left: 0, top: 0 } : at}
    >
      {shown.text}
      {shown.key !== null && <span className="wavelyne-kit-tip-key">{shown.key}</span>}
    </div>,
    document.body,
  );
}
