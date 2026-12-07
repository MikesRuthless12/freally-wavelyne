/**
 * ⛔ **THE CHAT LOG IS A LIST, AND A LIST HOLDS ONLY ITEMS.**
 *
 * ▶ The scroll sentinel was a bare `<div>` directly inside the `<ul>` — invalid
 * DOM that React warns about and a screen reader announces as a list item
 * with nothing in it. ⚠ Asserted on the rendered tree, not on the source: the
 * question is what a producer's assistive technology is handed.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { useRoom } from '../../state/room';
import { Chat } from './Chat';

/** ⚠ jsdom has no layout, so no `scrollIntoView`; the log calls it on every new line. */
const scrolled = vi.fn();

beforeAll(() => {
  Element.prototype.scrollIntoView = scrolled;
});

afterEach(() => {
  act(() => {
    useRoom.setState({ chat: [] });
  });
});

describe('the chat log', () => {
  it('⛔ has nothing but <li> children, empty or not', () => {
    const { container, rerender } = render(<Chat members={[]} onSend={() => undefined} />);
    const log = () => container.querySelector('ul.wavelyne-chat-log');

    const tags = () => [...(log()?.children ?? [])].map((child) => child.tagName);
    expect(log()).not.toBeNull();
    expect(tags().filter((tag) => tag !== 'LI')).toEqual([]);

    act(() => {
      useRoom.setState({ chat: [{ from: 'someone', text: 'hello', at: 1 }] });
    });
    rerender(<Chat members={[]} onSend={() => undefined} />);
    // ⚠ And the line really is there — "no stray children" is true of a log
    // that rendered nothing at all.
    expect(screen.getAllByTestId('room-chat-line')).toHaveLength(1);
    expect(tags().filter((tag) => tag !== 'LI')).toEqual([]);
    // ⚠ And anything in the list that is not a line is hidden from the count a
    // screen reader announces.
    const extras = [...(log()?.children ?? [])].filter(
      (child) => child.getAttribute('data-testid') !== 'room-chat-line',
    );
    for (const extra of extras) expect(extra.getAttribute('aria-hidden')).toBe('true');
  });

  it('⚠ still scrolls to the newest line', () => {
    scrolled.mockClear();
    render(<Chat members={[]} onSend={() => undefined} />);
    act(() => {
      useRoom.setState({ chat: [{ from: 'someone', text: 'again', at: 2 }] });
    });
    expect(scrolled).toHaveBeenCalled();
  });
});
