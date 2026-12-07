/**
 * Dragging one element onto another — **on pointer events, and that is the
 * whole point of this module.**
 *
 * ⛔ **Tauri's WebView2 swallows HTML5 drag-and-drop inside the page.**
 * `dragDropEnabled` defaults to true, and on Windows that hands every drag
 * gesture to Tauri's OS file-drop handler before the page ever sees it. So
 * `draggable` + `onDragStart` + `onDrop` is wired, correct, covered by a passing
 * Playwright test, and **does nothing in the shipped application** — Chromium
 * has no Tauri layer under it, which is exactly why the suite stays green.
 * Reordering the mixer and folding a track into a group both shipped that way
 * at Phase 4 and were found by driving the built binary.
 *
 * ⛔ **Do not "fix" it by turning `dragDropEnabled` off.** That is what receives
 * files dragged in from Explorer, which the arrangement's import needs.
 *
 * ⚠ **No pointer capture, deliberately.** Capture would send every `pointermove`
 * to the element the gesture started on, so the only way left to ask *what is
 * under the pointer* is `document.elementFromPoint` — which jsdom does not
 * implement, so every unit test would exercise a different path from the shipped
 * app. Listening on the window instead means `event.target` is the element under
 * the pointer in WebView2, in Chromium and in jsdom alike, and the test drives
 * the code the producer drives. The window listeners are what capture was for:
 * the gesture still ends correctly if the pointer leaves the element, or the
 * window.
 *
 * ⚠ **A drag only begins after {@link THRESHOLD_PX}.** A strip is also a click
 * target (select) and a double-click target (rename); a gesture that started
 * dragging on the first pixel would eat both.
 */

/** How far the pointer must travel before a press becomes a drag. */
export const THRESHOLD_PX = 4;

/**
 * ⛔ **The drag family the Plugins tab and the device rack's gaps share.**
 *
 * ⚠ **Here rather than in either component**, because both need it and a
 * constant exported from one of them makes the other import a panel to learn a
 * string — an edge between two features that have nothing else to say to each
 * other, and one React's fast-refresh rule complains about besides.
 */
export const PLUGIN_DRAG_GROUP = 'plugin';

/**
 * Controls that own the pointer themselves.
 *
 * ⛔ A fader, a knob, a select or a button already has a gesture, and a drag
 * that started on one of them belongs to it. Without this, pulling a fader down
 * would also reorder the rack.
 */
const INTERACTIVE = 'input, textarea, select, button, a, [role="slider"], [contenteditable="true"]';

/** What a drag reports back. ⚠ `to` is `null` for a drop on nothing, and for a cancel. */
export interface PointerDrag {
  /**
   * Which family of elements this drag moves within.
   *
   * ⚠ Two families share the document — the mixer's strips and the
   * arrangement's headers — and a strip dropped on a header means nothing.
   */
  readonly group: string;
  readonly onStart?: (id: string) => void;
  /** Every time the element under the pointer changes. ⚠ Never the source's own id. */
  readonly onOver?: (id: string | null) => void;
  /** Once, when the gesture finishes. ⚠ Only ever called if `onStart` was. */
  readonly onEnd?: (from: string, to: string | null) => void;
}

/**
 * The attributes that make an element a member of a drag family — both a source
 * and a drop target.
 *
 * ⚠ One pair of attributes for both roles, because in a reorder every element
 * is both, and two vocabularies would be two places to forget one.
 */
export function dragMember(group: string, id: string): Record<string, string> {
  return { 'data-drag-group': group, 'data-drag-id': id };
}

/** The id of the drag-family member under this event target, if any. */
function memberAt(node: EventTarget | null, group: string): string | null {
  if (!(node instanceof Element)) return null;
  const found = node.closest(`[data-drag-group="${CSS.escape(group)}"]`);
  return found?.getAttribute('data-drag-id') ?? null;
}

/**
 * Begins a drag from a `pointerdown`.
 *
 * ⚠ Returns immediately — and having done nothing — for a press that is not a
 * drag: a secondary button, or one that landed on a control of its own. The
 * caller's other `pointerdown` work (selecting the strip) still runs, which is
 * why this does not `preventDefault`.
 */
export function startPointerDrag(
  event: React.PointerEvent<Element>,
  id: string,
  drag: PointerDrag,
): void {
  // ⚠ The primary button only. A pen's barrel button and a right-click both
  // report something else, and neither is a drag.
  if (event.button !== 0) return;
  if (memberAt(event.target, drag.group) === null) return;
  // ⚠ A control is pressed, not dragged — unless it says it is a handle (a device card's head,
  // which selects when pressed and reorders when dragged, as Ableton's title bar does).
  if (
    event.target instanceof Element &&
    event.target.closest(INTERACTIVE) !== null &&
    event.target.closest('[data-drag-handle="true"]') === null
  ) {
    return;
  }

  const pointerId = event.pointerId;
  const fromX = event.clientX;
  const fromY = event.clientY;
  let started = false;
  let over: string | null = null;

  const setOver = (next: string | null): void => {
    if (next === over) return;
    over = next;
    drag.onOver?.(next);
  };

  const finish = (to: string | null): void => {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', up);
    window.removeEventListener('pointercancel', cancel);
    window.removeEventListener('keydown', key, true);
    if (!started) return;
    document.documentElement.removeAttribute('data-dragging');
    drag.onEnd?.(id, to);
  };

  function move(moved: PointerEvent): void {
    if (moved.pointerId !== pointerId) return;
    if (!started) {
      if (
        Math.abs(moved.clientX - fromX) < THRESHOLD_PX &&
        Math.abs(moved.clientY - fromY) < THRESHOLD_PX
      )
        return;
      started = true;
      // ⚠ Nothing selects text while a drag is in flight. Without this, dragging
      // a strip sweeps a selection across every track name it passes.
      document.documentElement.setAttribute('data-dragging', 'true');
      drag.onStart?.(id);
    }
    // ⛔ **The source's own id is never an `over`.** A strip dropped on itself
    // is not a reorder, and highlighting it as a target says it would be.
    const under = memberAt(moved.target, drag.group);
    setOver(under === id ? null : under);
  }

  function up(ended: PointerEvent): void {
    if (ended.pointerId !== pointerId) return;
    // ⚠ Resolved from the `pointerup` rather than trusting the last `pointermove`:
    // a pointer can come up somewhere it never moved through, and a drop is
    // decided by where the button was released.
    const under = memberAt(ended.target, drag.group);
    finish(started && under !== id ? under : null);
  }

  function cancel(ended: PointerEvent): void {
    if (ended.pointerId !== pointerId) return;
    finish(null);
  }

  /**
   * ⚠ `Escape` abandons a drag, which is what it does in every other
   * application. ⛔ And the key is the drag's: claimed, so the layer or the
   * dispatcher underneath does not act on the same press (review, 2026-10-30).
   */
  function key(pressed: KeyboardEvent): void {
    if (pressed.key !== 'Escape') return;
    pressed.preventDefault();
    finish(null);
  }

  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', up);
  window.addEventListener('pointercancel', cancel);
  window.addEventListener('keydown', key, true);
}
