/**
 * ⛔ **`useWornTheme`: the theme `<html>` wears, followed** — the one observer the stage's scene
 * and the Sheets panel's pages repaint by (Phase M4 /simplify, REUSE#10: it was copied into each).
 */
import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import { applyTheme, useWornTheme } from './theme';

function Worn() {
  return <span data-testid="worn">{useWornTheme()}</span>;
}

afterEach(() => {
  document.documentElement.removeAttribute('data-theme');
});

describe('⛔ useWornTheme', () => {
  it('reads the worn theme, and follows the attribute as it changes', async () => {
    applyTheme('light');
    render(<Worn />);
    expect(screen.getByTestId('worn').textContent).toBe('light');
    await act(async () => {
      applyTheme('dark');
      // ⚠ A mutation observer is told in a microtask.
      await Promise.resolve();
    });
    expect(screen.getByTestId('worn').textContent).toBe('dark');
  });

  it('is dark where nothing says otherwise', () => {
    render(<Worn />);
    expect(screen.getByTestId('worn').textContent).toBe('dark');
  });
});
