/**
 * ⛔⛔ **THE PATTERN RACK'S PATTERN IS THE ONE THE ARRANGEMENT DRAWS** — TASK-901 (the owner,
 * 2026-11-16: *"ensure that when you add a pattern, that when you click it in the history,
 * that you can always click to draw it in the arrangement view when the drawing tool is
 * selected"*; *the history* is the pattern list, his answer of the same night).
 *
 * ▶ The rack made patterns and opened them, and the arrangement's picker never heard: only a
 * press in the arrangement's own list picked one. So *New pattern*, then the Draw tool, then a
 * click on a track, placed nothing (the release build over CDP, 2026-11-16).
 *
 * The real rack, its real keys; what is asserted is the picker's own state. The gestures that
 * draw the pick are `arrangement/pickdraw.test.tsx`. Coverage id: `@arrange.paint-picked-pattern`.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { PatternRackView } from '../../bindings/PatternRackView';

const SHAPE = {
  bars: 1,
  grid: 16,
  lengthTicks: 3840,
  stepTicks: 240,
  steps: 16,
  swing: 0,
  maxSteps: 256,
  barSteps: 16,
} as const;

const { asks, reply } = vi.hoisted(() => ({
  asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
  reply: { view: null as PatternRackView | null, afterEdit: null as PatternRackView | null },
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    if (name === 'pattern_rack') return Promise.resolve(reply.view);
    if (name === 'arrangement_palette') return Promise.resolve({ items: [] });
    if (name === 'paint_pick') return Promise.resolve(1);
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

// ⚠ The edit lands: what the model would answer is the rack's next read.
vi.mock('../../state/commit', () => ({
  commitSeam: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    if (reply.afterEdit !== null) reply.view = reply.afterEdit;
    return Promise.resolve(true);
  }),
}));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (key: string, opts?: { readonly number?: number }) =>
      key === 'patterns.newName' ? `Pattern ${String(opts?.number)}` : key,
  }),
}));

const { PatternRack } = await import('./PatternRack');
const { resetPatternRackForTest } = await import('../../state/patternrack');
const { resetArrangementForTest, useArrangement } = await import('../../state/arrangement');
const { resetPickerForTest, usePicker } = await import('../../state/picker');

function aRack(ids: string[]): PatternRackView {
  return {
    patterns: ids.map((id, at) => ({ id, name: `Pattern ${String(at + 1)}`, rows: [], ...SHAPE })),
    tracks: [{ id: 'track-keys', name: 'Keys', kind: 'midi' }],
    maxRows: 512,
    maxPatterns: 512,
    ppq: 960,
  };
}

async function open(): Promise<void> {
  render(<PatternRack />);
  await waitFor(() => {
    expect(screen.getByTestId('pattern-rack')).toBeInTheDocument();
  });
}

const picked = (): string | null => usePicker.getState().current;

beforeEach(() => {
  asks.length = 0;
  reply.view = aRack(['pattern-1', 'pattern-2']);
  reply.afterEdit = null;
  resetPatternRackForTest();
  resetArrangementForTest();
  resetPickerForTest();
  Object.defineProperty(Element.prototype, 'scrollIntoView', {
    configurable: true,
    writable: true,
    value: vi.fn(),
  });
});

afterEach(() => {
  resetPickerForTest();
  resetArrangementForTest();
});

describe('⛔ the rack’s pattern is the pick', () => {
  it('⛔ New pattern: the pattern it makes is what the arrangement draws next', async () => {
    await open();
    reply.afterEdit = aRack(['pattern-1', 'pattern-2', 'pattern-3']);
    fireEvent.click(screen.getByTestId('pattern-add'));
    await waitFor(() => {
      expect(picked()).toBe('rack:pattern-3');
    });
    // ⚠ Told to Rust, so the arrangement in a window of its own draws it too.
    expect(asks.filter((ask) => ask.name === 'paint_pick').at(-1)?.args).toEqual({
      key: 'rack:pattern-3',
    });
    // ⚠ And no tool was chosen for the producer: making a pattern is not picking up a brush.
    expect(useArrangement.getState().tool).toBe('pointer');
  });

  it('⛔ a pattern pressed in the rack’s list is what the arrangement draws next', async () => {
    await open();
    const field = screen.getByTestId('pattern-open');
    act(() => {
      field.focus();
    });
    fireEvent.click(field);
    fireEvent.click(await screen.findByTestId('pattern-option-pattern-2'));
    await waitFor(() => {
      expect(picked()).toBe('rack:pattern-2');
    });
  });

  it('⚠ the rack opening on its first pattern by itself picks nothing', async () => {
    await open();
    // ⚠ A read's fallback is no producer's press (R6C-1): nothing was chosen.
    expect(picked()).toBeNull();
    expect(asks.some((ask) => ask.name === 'paint_pick')).toBe(false);
  });
});
