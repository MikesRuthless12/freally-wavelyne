import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { THRESHOLD_PX, dragMember, startPointerDrag } from '../lib/pointerDrag';
import { guardDisabled, PRESSES } from './disabled';

/**
 * ⛔ TASK-430A: a press on a disabled control reaches no handler — the
 * element's own, or one above it (a row's press, a drag's start) — whatever
 * the engine dispatches to it.
 */
describe('⛔ the app-wide disabled guard (TASK-430A)', () => {
  let uninstall: () => void = () => undefined;
  beforeEach(() => {
    uninstall = guardDisabled(window);
  });
  afterEach(() => {
    uninstall();
    cleanup();
  });

  it('stops every press on a disabled button before React sees it', () => {
    const own = vi.fn();
    const above = vi.fn();
    render(
      <div onPointerDown={above} onClick={above} onContextMenu={above}>
        <button
          type="button"
          disabled
          data-testid="b"
          onPointerDown={own}
          onPointerUp={own}
          onMouseDown={own}
          onContextMenu={own}
          onDoubleClick={own}
        >
          <span data-testid="label">Export</span>
        </button>
      </div>,
    );
    for (const target of [screen.getByTestId('b'), screen.getByTestId('label')]) {
      fireEvent.pointerDown(target);
      fireEvent.pointerUp(target);
      fireEvent.mouseDown(target);
      fireEvent.contextMenu(target);
      fireEvent.doubleClick(target);
    }
    expect(own).not.toHaveBeenCalled();
    expect(above).not.toHaveBeenCalled();
  });

  it('stops every press, click included, on an aria-disabled control', () => {
    const own = vi.fn();
    render(
      <span
        role="button"
        tabIndex={-1}
        aria-disabled="true"
        data-testid="s"
        onClick={own}
        onPointerDown={own}
      >
        Locked
      </span>,
    );
    fireEvent.pointerDown(screen.getByTestId('s'));
    fireEvent.click(screen.getByTestId('s'));
    expect(own).not.toHaveBeenCalled();
  });

  it('lets an enabled control answer, and hover through', () => {
    const own = vi.fn();
    const enter = vi.fn();
    render(
      <button
        type="button"
        data-testid="b"
        onClick={own}
        onPointerDown={own}
        onPointerEnter={enter}
      >
        Go
      </button>,
    );
    fireEvent.pointerDown(screen.getByTestId('b'));
    fireEvent.click(screen.getByTestId('b'));
    expect(own).toHaveBeenCalledTimes(2);
  });

  /**
   * ⛔ 488.2: **a release is stopped only when its press was.** A drag that began on an enabled
   * strip ends on the window's `pointerup` (`lib/pointerDrag.ts`, no pointer capture, by design);
   * let go over a disabled button inside the strip it lands on, it must still drop there — never
   * stay alive and drop at the next click, wherever that is.
   */
  it('⛔ lets the release of a press that began elsewhere through, over a disabled control', () => {
    document.body.innerHTML = '';
    const member = (id: string): HTMLElement => {
      const node = document.createElement('div');
      for (const [key, value] of Object.entries(dragMember('strip', id))) {
        node.setAttribute(key, value);
      }
      document.body.append(node);
      return node;
    };
    const a = member('a');
    const b = member('b');
    const locked = document.createElement('button');
    locked.disabled = true;
    b.append(locked);
    /** A real pointer event (jsdom has no `PointerEvent`), bubbling to the window. */
    const fire = (node: EventTarget, type: string, x: number): void => {
      const event = new MouseEvent(type, { bubbles: true, cancelable: true, clientX: x });
      Object.defineProperty(event, 'pointerId', { value: 1 });
      node.dispatchEvent(event);
    };
    const onEnd = vi.fn();
    fire(a, 'pointerdown', 0);
    startPointerDrag(
      {
        button: 0,
        pointerId: 1,
        clientX: 0,
        clientY: 0,
        target: a,
        currentTarget: a,
      } as unknown as React.PointerEvent<Element>,
      'a',
      { group: 'strip', onEnd },
    );
    fire(b, 'pointermove', THRESHOLD_PX * 3);
    fire(locked, 'pointerup', THRESHOLD_PX * 3);
    expect(onEnd).toHaveBeenCalledWith('a', 'b');
    expect(document.documentElement.hasAttribute('data-dragging')).toBe(false);
    document.body.innerHTML = '';
  });

  it('⛔ and stops the release of a press it stopped, wherever it comes up', () => {
    const own = vi.fn();
    render(
      <>
        <button type="button" disabled data-testid="locked" onPointerDown={own}>
          Export
        </button>
        <div data-testid="free" onPointerUp={own} onMouseUp={own} />
      </>,
    );
    fireEvent.pointerDown(screen.getByTestId('locked'));
    fireEvent.mouseDown(screen.getByTestId('locked'));
    fireEvent.pointerUp(screen.getByTestId('free'));
    fireEvent.mouseUp(screen.getByTestId('free'));
    expect(own).not.toHaveBeenCalled();
    // ⚠ The next gesture, begun where nothing is disabled, is its own again.
    fireEvent.pointerDown(screen.getByTestId('free'));
    fireEvent.pointerUp(screen.getByTestId('free'));
    expect(own).toHaveBeenCalledTimes(1);
  });

  it('guards the presses it names, and uninstalls', () => {
    expect(PRESSES).toContain('contextmenu');
    uninstall();
    const own = vi.fn();
    render(
      <button type="button" disabled data-testid="b" onPointerDown={own}>
        Go
      </button>,
    );
    fireEvent.pointerDown(screen.getByTestId('b'));
    expect(own).toHaveBeenCalledTimes(1);
    uninstall = guardDisabled(window);
  });
});
