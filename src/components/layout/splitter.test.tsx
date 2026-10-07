/**
 * ⛔⛔ **A SPLITTER FOLLOWS THE POINTER IN ARABIC TOO** — CRB9.
 *
 * ▶ Under `dir="rtl"` the frame's row is mirrored: the File Explorer — the
 * column that grows at the START — sits on the RIGHT. The drag maths still
 * assumed the start was on the left, so an Arabic producer dragging the
 * boundary right watched it run left, and `→` shrank the column it should have
 * grown. ⚠ Only a VERTICAL boundary mirrors: up is up in every script.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { Splitter } from './Splitter';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';

vi.mock('../../lib/backend', () => ({
  hasBackend: () => false,
  callBackend: vi.fn(() => Promise.resolve(undefined)),
}));

const sizeOf = (id: 'explorer' | 'mixer'): number => usePreferences.getState().panelSizes[id];

function drag(testId: string, from: number, to: number, axis: 'x' | 'y'): void {
  const handle = screen.getByTestId(testId);
  const at = (value: number) => (axis === 'x' ? { clientX: value } : { clientY: value });
  fireEvent.pointerDown(handle, { button: 0, pointerId: 1, ...at(from) });
  fireEvent.pointerMove(handle, { pointerId: 1, ...at(to) });
  fireEvent.pointerUp(handle, { pointerId: 1, ...at(to) });
}

beforeEach(() => {
  resetPreferencesForTest();
  // ⚠ The explorer opens well above its floor — one command key and its
  // padding (`KEY_COLUMN_MIN`) — so a drag either way is a drag, not a clamp.
  usePreferences.setState({
    panelSizes: { ...usePreferences.getState().panelSizes, explorer: 400, mixer: 300 },
  });
});

describe('a vertical splitter', () => {
  it('grows the start column as the pointer moves right, left to right', () => {
    render(
      <div dir="ltr">
        <Splitter id="explorer" orientation="vertical" grows="start" label="Explorer" />
      </div>,
    );
    drag('splitter-explorer', 500, 540, 'x');
    expect(sizeOf('explorer')).toBe(440);
  });

  it('⛔ shrinks the start column as the pointer moves right, right to left', () => {
    // ⚠ The start column is on the RIGHT in Arabic, so moving the boundary
    // right takes width away from it — the boundary follows the pointer.
    render(
      <div dir="rtl">
        <Splitter id="explorer" orientation="vertical" grows="start" label="Explorer" />
      </div>,
    );
    drag('splitter-explorer', 500, 540, 'x');
    expect(sizeOf('explorer')).toBe(360);
  });

  it('⛔ moves the boundary the way the arrow points, right to left', () => {
    render(
      <div dir="rtl">
        <Splitter id="explorer" orientation="vertical" grows="start" label="Explorer" />
      </div>,
    );
    fireEvent.keyDown(screen.getByTestId('splitter-explorer'), { key: 'ArrowRight' });
    expect(sizeOf('explorer')).toBe(392);
    fireEvent.keyDown(screen.getByTestId('splitter-explorer'), { key: 'ArrowLeft' });
    fireEvent.keyDown(screen.getByTestId('splitter-explorer'), { key: 'ArrowLeft' });
    expect(sizeOf('explorer')).toBe(408);
  });
});

describe('a horizontal splitter', () => {
  it('is not mirrored: up is up in every script', () => {
    render(
      <div dir="rtl">
        <Splitter id="mixer" orientation="horizontal" grows="end" label="Mixer" />
      </div>,
    );
    drag('splitter-mixer', 500, 460, 'y');
    expect(sizeOf('mixer')).toBe(340);
  });
});
