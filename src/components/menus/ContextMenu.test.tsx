/**
 * ⛔ **A right-click menu's Esc is its own** — review, 2026-10-30 (C-5).
 *
 * ▶ The menu heard Esc on `window`, registered after the application's
 * shortcut dispatcher and never claiming the key, so the dispatcher ran
 * `editor.clearSelection` first: closing the explorer's *Import as parts* menu
 * also threw away the arrangement's selection. And closing it left a keyboard
 * user on `body` rather than the row they opened it from (C-8).
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { ContextMenu } from './ContextMenu';

function Menu({ onClose }: { onClose: () => void }) {
  return (
    <ContextMenu target={{ x: 10, y: 10 }} label="Menu" testId="menu" onClose={onClose}>
      <button type="button" role="menuitem" data-testid="entry">
        Entry
      </button>
    </ContextMenu>
  );
}

describe('⛔ ContextMenu and Esc', () => {
  it('closes on Esc before the window’s dispatcher hears it, and claims the key', () => {
    // ⚠ Registered first, as `useShortcuts` is: the app's dispatcher.
    const dispatcher = vi.fn((event: KeyboardEvent) => event.defaultPrevented);
    window.addEventListener('keydown', dispatcher);
    const onClose = vi.fn();
    render(<Menu onClose={onClose} />);
    fireEvent.keyDown(screen.getByTestId('entry'), { key: 'Escape' });
    window.removeEventListener('keydown', dispatcher);
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(dispatcher).toHaveReturnedWith(true);
  });

  it('gives focus back to what opened it, when it closes', () => {
    const { rerender } = render(<button type="button" data-testid="row" />);
    const row = screen.getByTestId('row');
    row.focus();
    rerender(
      <>
        <button type="button" data-testid="row" />
        <Menu onClose={() => {}} />
      </>,
    );
    expect(document.activeElement).toBe(screen.getByTestId('entry'));
    rerender(<button type="button" data-testid="row" />);
    expect(document.activeElement).toBe(screen.getByTestId('row'));
  });
});
