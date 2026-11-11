/**
 * ⛔⛔ **DISABLED MEANS DISABLED, APP-WIDE** — TASK-430A (owner, 2026-11-04, on
 * the installed 0.12.0: *"when a button is disabled, you should not be able to
 * click it whatsoever"*).
 *
 * Chromium and WebView2 withhold only `click` from a disabled `<button>`: its
 * `pointerdown`, `pointerup`, `mousedown`, `contextmenu` and the rest still
 * arrive, and React hands them to whatever handler sits on the element or above
 * it (a row's press, a drag's start). An element marked `aria-disabled="true"`
 * — a `role="button"` span, a scrollbar with nothing to scroll — gets every
 * event, `click` included.
 *
 * ▶ So one listener on the window, **in the capture phase**, runs before React's
 * own (React listens at the root, inside the window): a press whose target is,
 * or sits inside, a disabled control is stopped there and its default
 * prevented. Nothing reaches a handler; the components draw no press
 * (`HardButton`'s guards) and the stylesheets no hover (`disabled.hover.test.ts`).
 *
 * ⚠ Hover itself (`pointerover` / `pointerenter`) is not stopped here: React
 * builds enter and leave from `pointerout`'s pairs, and stopping one would lose
 * the enabled neighbour's. The components and the sheets answer hover.
 *
 * ⛔⛔ 488.2: **a release (`pointerup`, `mouseup`) is stopped when ITS PRESS was — never for
 * where it comes up.** A drag begun on an enabled strip ends on the window's own `pointerup`
 * (`lib/pointerDrag.ts`, no pointer capture by design; the drum grid's and the rack's paint
 * strokes the same): stopped because the pointer came up over a disabled button, the drag stayed
 * alive and dropped at the next click, wherever that was. And a press stopped on a disabled
 * control keeps its release from the control it comes up over.
 */

/** The presses a disabled control never answers. */
export const PRESSES = [
  'pointerdown',
  'pointerup',
  'mousedown',
  'mouseup',
  'click',
  'dblclick',
  'auxclick',
  'contextmenu',
] as const;

/** A disabled control, or an element inside one. */
const DISABLED = ':disabled, [aria-disabled="true"]';

/** Whether a press aimed at `target` is a press on a disabled control. */
export function pressesDisabled(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest(DISABLED) !== null;
}

/** A press, and the release that ends it (a pointer's by its id; the mouse's is one). */
const RELEASE_OF: Partial<Record<string, string>> = {
  pointerup: 'pointerdown',
  mouseup: 'mousedown',
};

/** Which gesture an event belongs to: `pointerdown:7`, `mousedown:mouse`. */
function gestureOf(type: string, event: Event): string {
  const id = (event as Partial<PointerEvent>).pointerId;
  return type.startsWith('pointer') ? `pointerdown:${String(id ?? -1)}` : 'mousedown:mouse';
}

/**
 * Installs the guard on a window (the main one, and each detached panel's,
 * which is the same entry). Returns the uninstall, for tests.
 */
export function guardDisabled(win: Window = window): () => void {
  /** The gestures whose press was stopped, so whose release is too. */
  const stopped = new Set<string>();
  const halt = (event: Event): void => {
    event.stopImmediatePropagation();
    event.preventDefault();
  };
  const stop = (event: Event): void => {
    const press = RELEASE_OF[event.type];
    if (press !== undefined) {
      if (stopped.delete(gestureOf(press, event))) halt(event);
      return;
    }
    if (event.type === 'pointerdown' || event.type === 'mousedown') {
      // ⚠ A new press starts its gesture afresh: a release the window never heard (let go
      // outside it) leaves nothing behind to stop the next one's.
      const gesture = gestureOf(event.type, event);
      stopped.delete(gesture);
      if (!pressesDisabled(event.target)) return;
      stopped.add(gesture);
      halt(event);
      return;
    }
    if (pressesDisabled(event.target)) halt(event);
  };
  for (const type of PRESSES) win.addEventListener(type, stop, { capture: true });
  return () => {
    for (const type of PRESSES) win.removeEventListener(type, stop, { capture: true });
  };
}
