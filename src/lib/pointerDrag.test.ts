/**
 * The pointer-drag gesture — **the fix for the defect a green suite could not
 * see.**
 *
 * ⛔ The claim worth testing here is not "a drag reorders things". It is that
 * the gesture is made of **pointer** events, because the HTML5 one it replaces
 * was wired, unit-tested, e2e-tested, green — and completely dead in the
 * shipped application, where WebView2 hands every in-page drag to Tauri's
 * file-drop handler before the page sees it. A test that fired `dragstart`
 * could never have found that, and this file is the shape that can: it drives
 * the same `pointerdown` / `pointermove` / `pointerup` a producer's mouse does.
 *
 * ⚠ **`window` is where the listeners live**, so every move here is dispatched
 * on a real element and allowed to bubble — which is exactly what happens in
 * the browser, and is why `event.target` is the element under the pointer.
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import { THRESHOLD_PX, dragMember, startPointerDrag } from './pointerDrag';

/** The two members of a drag family, in a document. */
function family(): { a: HTMLElement; b: HTMLElement; child: HTMLElement } {
  document.body.innerHTML = '';
  const make = (id: string): HTMLElement => {
    const node = document.createElement('div');
    for (const [key, value] of Object.entries(dragMember('strip', id))) {
      node.setAttribute(key, value);
    }
    document.body.append(node);
    return node;
  };
  const a = make('a');
  const b = make('b');
  // ⚠ A press lands on a child far more often than on the member itself.
  const child = document.createElement('span');
  b.append(child);
  return { a, b, child };
}

/** A React-shaped `pointerdown` over a real DOM node. */
function press(
  node: HTMLElement,
  over: EventTarget = node,
  init: { button?: number } = {},
): React.PointerEvent<Element> {
  return {
    button: init.button ?? 0,
    pointerId: 1,
    clientX: 0,
    clientY: 0,
    target: over,
    currentTarget: node,
  } as unknown as React.PointerEvent<Element>;
}

/**
 * Dispatches a real pointer event, the way the browser does.
 *
 * ⚠ A `MouseEvent` with a `pointerId` on it: jsdom has no `PointerEvent`, and
 * what this module reads off the event — `target`, `pointerId`, `clientX` — is
 * the same either way. ⛔ `bubbles`, because the listeners are on the window and
 * the whole design depends on the event reaching them with its own target.
 */
function fire(node: EventTarget, type: string, x: number, y: number): void {
  const event = new MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y });
  Object.defineProperty(event, 'pointerId', { value: 1 });
  node.dispatchEvent(event);
}

afterEach(() => {
  document.documentElement.removeAttribute('data-dragging');
  document.body.innerHTML = '';
});

describe('the pointer drag', () => {
  it('⛔ reports a drop through pointer events, never drag events', () => {
    const { a, b } = family();
    const onStart = vi.fn();
    const onEnd = vi.fn();
    startPointerDrag(press(a), 'a', { group: 'strip', onStart, onEnd });

    fire(b, 'pointermove', 100, 0);
    fire(b, 'pointerup', 100, 0);

    expect(onStart).toHaveBeenCalledWith('a');
    expect(onEnd).toHaveBeenCalledWith('a', 'b');
  });

  it('⛔ never starts before the pointer has travelled, so a click still clicks', () => {
    // ⛔ The strip is a click target (select) and a double-click target
    // (rename). A gesture that began on the first pixel would eat both.
    const { a, b } = family();
    const onStart = vi.fn();
    const onEnd = vi.fn();
    startPointerDrag(press(a), 'a', { group: 'strip', onStart, onEnd });

    fire(b, 'pointermove', THRESHOLD_PX - 1, 0);
    fire(a, 'pointerup', THRESHOLD_PX - 1, 0);

    expect(onStart).not.toHaveBeenCalled();
    expect(onEnd).not.toHaveBeenCalled();
  });

  it('finds the member a press or a drop landed on through a child element', () => {
    const { a, child } = family();
    const onOver = vi.fn();
    const onEnd = vi.fn();
    startPointerDrag(press(a), 'a', { group: 'strip', onOver, onEnd });

    fire(child, 'pointermove', 100, 0);
    fire(child, 'pointerup', 100, 0);

    expect(onOver).toHaveBeenCalledWith('b');
    expect(onEnd).toHaveBeenCalledWith('a', 'b');
  });

  it('⛔ never offers the source as its own drop target', () => {
    const { a } = family();
    const onOver = vi.fn();
    const onEnd = vi.fn();
    startPointerDrag(press(a), 'a', { group: 'strip', onOver, onEnd });

    fire(a, 'pointermove', 100, 0);
    fire(a, 'pointerup', 100, 0);

    expect(onOver).not.toHaveBeenCalledWith('a');
    expect(onEnd).toHaveBeenCalledWith('a', null);
  });

  it('reports a target only when it changes, so a caller may hold it in state', () => {
    const { a, b, child } = family();
    const onOver = vi.fn();
    startPointerDrag(press(a), 'a', { group: 'strip', onOver });

    fire(b, 'pointermove', 100, 0);
    fire(child, 'pointermove', 101, 0);
    fire(b, 'pointermove', 102, 0);
    fire(b, 'pointerup', 102, 0);

    expect(onOver.mock.calls).toEqual([['b']]);
  });

  it('⛔ leaves a control that owns the pointer alone', () => {
    // ⛔ A fader, a knob, a select and a button each have a gesture already.
    // Without this, pulling a fader down would also reorder the rack.
    const { a } = family();
    const fader = document.createElement('div');
    fader.setAttribute('role', 'slider');
    a.append(fader);
    const onStart = vi.fn();
    startPointerDrag(press(a, fader), 'a', { group: 'strip', onStart });

    fire(a, 'pointermove', 100, 0);
    fire(a, 'pointerup', 100, 0);

    expect(onStart).not.toHaveBeenCalled();
  });

  it('ignores anything but the primary button', () => {
    const { a, b } = family();
    const onStart = vi.fn();
    startPointerDrag(press(a, a, { button: 2 }), 'a', { group: 'strip', onStart });

    fire(b, 'pointermove', 100, 0);
    fire(b, 'pointerup', 100, 0);

    expect(onStart).not.toHaveBeenCalled();
  });

  it('⛔ drops on nothing when the pointer comes up outside the family', () => {
    const { a } = family();
    const outside = document.createElement('div');
    document.body.append(outside);
    const onEnd = vi.fn();
    startPointerDrag(press(a), 'a', { group: 'strip', onEnd });

    fire(outside, 'pointermove', 100, 0);
    fire(outside, 'pointerup', 100, 0);

    expect(onEnd).toHaveBeenCalledWith('a', null);
  });

  it('never answers to another family', () => {
    // ⚠ The mixer's strips and the arrangement's headers share a document, and
    // a strip dropped on a header means nothing.
    const { a } = family();
    const header = document.createElement('div');
    header.setAttribute('data-drag-group', 'header');
    header.setAttribute('data-drag-id', 'z');
    document.body.append(header);
    const onEnd = vi.fn();
    startPointerDrag(press(a), 'a', { group: 'strip', onEnd });

    fire(header, 'pointermove', 100, 0);
    fire(header, 'pointerup', 100, 0);

    expect(onEnd).toHaveBeenCalledWith('a', null);
  });

  it('⚠ Escape abandons the drag, and the drop never happens', () => {
    const { a, b } = family();
    const onEnd = vi.fn();
    startPointerDrag(press(a), 'a', { group: 'strip', onEnd });

    fire(b, 'pointermove', 100, 0);
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(onEnd).toHaveBeenCalledWith('a', null);

    onEnd.mockClear();
    fire(b, 'pointerup', 100, 0);
    expect(onEnd).not.toHaveBeenCalled();
  });

  it('⛔ the Escape that abandons a drag is the drag’s alone', () => {
    // ▶ The review of M2's review fixes (2026-10-30): the key abandoned the
    // drag and went on to close the grade or the walkthrough as well, because
    // nothing claimed it. `useLayerEscape` and the dispatcher both stand down
    // for a key already claimed.
    const { a, b } = family();
    startPointerDrag(press(a), 'a', { group: 'strip', onEnd: vi.fn() });
    fire(b, 'pointermove', 100, 0);
    const escape = new KeyboardEvent('keydown', { key: 'Escape', cancelable: true });
    window.dispatchEvent(escape);
    expect(escape.defaultPrevented).toBe(true);
  });

  it('⛔ leaves nothing behind on the document when it ends', () => {
    // ⚠ `data-dragging` suppresses text selection for the length of the drag.
    // Left set, every selection in the application is dead for the session.
    const { a, b } = family();
    startPointerDrag(press(a), 'a', { group: 'strip' });

    fire(b, 'pointermove', 100, 0);
    expect(document.documentElement.getAttribute('data-dragging')).toBe('true');

    fire(b, 'pointerup', 100, 0);
    expect(document.documentElement.hasAttribute('data-dragging')).toBe(false);
  });
});
