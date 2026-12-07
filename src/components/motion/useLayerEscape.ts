/**
 * ⛔⛔ **`Esc` FOR A LAYER THAT NEVER HOLDS FOCUS** — the floating grade, the
 * walkthrough and a right-click menu (review, 2026-10-30: C-1, C-4, C-5, C-8;
 * and the review of those fixes).
 *
 * ▶ Each heard `Esc` only on its own element. A floating layer doesn't take
 * focus (and the walkthrough is non-modal so the producer works the window
 * through it), so the key went to the window's shortcut dispatcher instead,
 * where `Escape` is `editor.clearSelection`: the layer stayed and the
 * arrangement's selection went. The floating prompter found and fixed the
 * same trap (SB16, `PrompterView.tsx`); this is that fix, once.
 *
 * - **Heard on the document, before the window's dispatcher**, and claimed
 *   with `preventDefault`, the stand-down the dispatcher already honours.
 * - ⛔ **The newest layer answers, and only it.** Listeners run in the order
 *   they were added, so the first version closed the layer opened FIRST: the
 *   grade went, under a walkthrough the producer was reading. The open layers
 *   are a stack, and a menu opened over the walkthrough is the top of it.
 * - **An `Esc` something else already claimed is theirs** (`defaultPrevented`:
 *   a modal, a drag being abandoned), and so is one typed in a text field.
 * - **Focus goes back** to what held it when the layer opened, if the layer's
 *   closing left it nowhere (on `body`), without scrolling a list to it. A
 *   producer who clicked elsewhere meanwhile keeps their place. ⚠ The opener
 *   is taken at the render that mounts the layer, never in an effect: React's
 *   StrictMode runs effects twice, and the second run found the layer's own
 *   button already focused.
 *
 * ⚠ For a layer that is mounted while it is open and unmounted when it closes,
 * which is every caller.
 */

import { useEffect, useRef, useState } from 'react';

import { isTyping } from '../../lib/shortcuts';

/** The open layers, oldest first. */
const layers: object[] = [];

export function useLayerEscape(onClose: () => void): void {
  // ⚠ The newest `onClose`, without re-listening each time a parent hands a
  // new one.
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  });
  const [opener] = useState<Element | null>(() => document.activeElement);

  useEffect(() => {
    const me = {};
    layers.push(me);
    const listener = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      if (layers[layers.length - 1] !== me || isTyping(event.target)) return;
      event.preventDefault();
      close.current();
    };
    document.addEventListener('keydown', listener);
    return () => {
      document.removeEventListener('keydown', listener);
      layers.splice(layers.indexOf(me), 1);
      const now = document.activeElement;
      if (
        opener instanceof HTMLElement &&
        opener !== document.body &&
        opener.isConnected &&
        (now === null || now === document.body)
      )
        opener.focus({ preventScroll: true });
    };
  }, [opener]);
}
