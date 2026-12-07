/**
 * How a control tells the status bar what it does: **one attribute.**
 *
 * ```tsx
 * <button data-hint={t('hints.windowClose')}>…</button>
 * ```
 *
 * ⛔ **One delegated listener on the document, not a handler per control.**
 * There are already twelve hoverable things in the shell and Phase 2 adds a
 * transport, a mixer rack and a channel strip per track — a pair of
 * `onPointerEnter`/`onPointerLeave` props threaded through every one of them is
 * two dozen places to forget, and the failure mode of forgetting is a status
 * bar that keeps saying what the *last* control did. With delegation, adding a
 * hint to a new control is adding an attribute, and a control that has no hint
 * correctly clears the line.
 *
 * ⚠ **`pointerover` alone is enough, and `pointerout` would be a bug.** The
 * event fires on every element the pointer moves onto, including the plain
 * background between two controls — so one handler that resolves
 * `closest('[data-hint]')` and publishes it *or `null`* covers entering,
 * leaving and moving straight from one control to another. Pairing it with a
 * `pointerout` handler adds a clear that races the next control's set, because
 * out fires before over and both land in the same tick.
 *
 * ⚠ **`pointerout` with a null `relatedTarget` is the one extra**, because
 * moving the pointer off the window fires no `pointerover` on anything and the
 * bar would keep describing whatever it was last over. ⛔ It has to be
 * `pointerout` rather than `pointerleave`: `pointerleave` does **not bubble**,
 * so a listener on `document` would never see one dispatched at an element
 * inside it — the handler would be dead code that looked like a fix. The null
 * `relatedTarget` is what distinguishes "left the window" from "moved from one
 * element to the next", which fires the same event and must not clear.
 *
 * ⛔ **Focus is tracked too, and that is not decoration.** Wavelyne's commitment
 * is full keyboard operation. A status bar that only answers to a mouse is a
 * status bar that is blank for exactly the people who most need to be told what
 * the control they have landed on does.
 */

import { useEffect } from 'react';

import { setStatusHint } from '../../state/status';

/** The attribute a control carries. Named once so nothing spells it twice. */
export const HINT_ATTRIBUTE = 'data-hint';

/**
 * The attribute a **region** carries, holding its own name.
 *
 * ⛔ **What you are inside of is a different question from what you are over**,
 * and the bar was only ever answering the second. Standing anywhere in the
 * mixer said nothing at all unless the pointer happened to be on the region's
 * titlebar — so the one thing a producer most wants from a status bar, *where
 * am I*, was the one thing it would not say.
 */
export const REGION_ATTRIBUTE = 'data-region';

/**
 * The hint that applies to an event target, or `null`.
 *
 * ⛔ **`closest`, so the innermost wins.** A region header inside a region can
 * say something more specific than the region does, and the answer for a press
 * on the header is the header's. Exported and pure so the gate can drive it
 * with a plain DOM tree rather than by synthesising pointer events.
 *
 * ⚠ An empty `data-hint=""` resolves to `null` rather than to an empty line: a
 * control mid-refactor whose translation has not landed yet should fall back to
 * the idle text, not blank the bar.
 */
export function hintFrom(target: EventTarget | null): string | null {
  if (!(target instanceof Element)) return null;
  const owner = target.closest(`[${HINT_ATTRIBUTE}]`);
  if (owner === null) return null;
  const hint = owner.getAttribute(HINT_ATTRIBUTE);
  return hint === null || hint === '' ? null : hint;
}

/**
 * Which region an event target sits inside, or `null`.
 *
 * ⚠ `closest` again, so a nested region would win over its parent — there are
 * none today and the rule should not have to change when there are.
 */
export function regionFrom(target: EventTarget | null): string | null {
  if (!(target instanceof Element)) return null;
  const owner = target.closest(`[${REGION_ATTRIBUTE}]`);
  if (owner === null) return null;
  const region = owner.getAttribute(REGION_ATTRIBUTE);
  return region === null || region === '' ? null : region;
}

/**
 * Attaches the two pointer listeners and the two focus ones, for the life of
 * the application.
 *
 * ⚠ Called once per window — from `App`, or from `PanelWindow` in a detached
 * panel's window, never both. A second caller in the same window would double
 * every publish — harmless today because the value is the same, and exactly
 * the kind of thing that stops being harmless when a slot gains a counter.
 */
export function useStatusHints(): void {
  useEffect(() => {
    const onPointerOver = (event: PointerEvent) => {
      setStatusHint('pointer', hintFrom(event.target), regionFrom(event.target));
    };
    // ⚠ `relatedTarget === null` means the pointer went somewhere that is not
    // in this document — off the window, or onto browser chrome. Every ordinary
    // move between two elements also fires `pointerout`, with the element it
    // moved *to* as `relatedTarget`, and clearing on those would race the
    // `pointerover` that follows.
    const onPointerOut = (event: PointerEvent) => {
      if (event.relatedTarget === null) setStatusHint('pointer', null, null);
    };
    const onFocusIn = (event: FocusEvent) => {
      setStatusHint('focus', hintFrom(event.target), regionFrom(event.target));
    };
    // ⚠ Focus moving from one control to another fires `focusout` and then
    // `focusin` in the same tick, so this clear is immediately overwritten and
    // never reaches the screen. What it *does* catch is focus leaving for
    // nothing at all — a modal closing, a click on the background.
    const onFocusOut = () => {
      setStatusHint('focus', null, null);
    };

    document.addEventListener('pointerover', onPointerOver);
    document.addEventListener('pointerout', onPointerOut);
    document.addEventListener('focusin', onFocusIn);
    document.addEventListener('focusout', onFocusOut);
    return () => {
      document.removeEventListener('pointerover', onPointerOver);
      document.removeEventListener('pointerout', onPointerOut);
      document.removeEventListener('focusin', onFocusIn);
      document.removeEventListener('focusout', onFocusOut);
    };
  }, []);
}
