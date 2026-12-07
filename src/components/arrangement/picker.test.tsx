/**
 * ⛔⛔ **THE PICKER BESIDE THE ARRANGEMENT** — TASK-437O. What can be painted,
 * the current one shown, a press (or the keyboard) picks one and chooses the
 * paint tool; the toolbar's toggle hides it. Coverage id: `@arrange.pattern-paint`.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PaletteItem } from '../../bindings/PaletteItem';
import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const { resetArrangementForTest, useArrangement } = await import('../../state/arrangement');
const { resetPickerForTest, usePicker } = await import('../../state/picker');
const { ClipPicker } = await import('./ClipPicker');
const { Arrangement } = await import('./Arrangement');

const ITEMS: PaletteItem[] = [
  {
    kind: 'rack',
    id: 'beat',
    name: 'Beat',
    lengthTicks: FIXTURE_BAR * 2,
    tracks: ['t1'],
    sources: ['p1'],
    placements: 1,
  },
  {
    kind: 'pattern',
    id: 'hook',
    name: 'Hook',
    lengthTicks: FIXTURE_BAR,
    tracks: [],
    sources: ['hook'],
    placements: 3,
  },
  {
    kind: 'audio',
    id: 'vox-clip',
    name: 'Vox',
    lengthTicks: FIXTURE_BAR * 4,
    tracks: [],
    sources: ['vox'],
    placements: 1,
  },
];

beforeEach(() => {
  resetArrangementForTest();
  resetPickerForTest();
  callBackend.mockReset();
  callBackend.mockImplementation((command: string) =>
    Promise.resolve(command === 'arrangement_palette' ? { items: ITEMS } : undefined),
  );
  act(() => {
    useArrangement.setState({ view: emptyView() });
  });
});

afterEach(() => {
  resetArrangementForTest();
  resetPickerForTest();
});

async function shown(): Promise<HTMLElement> {
  render(<ClipPicker />);
  return screen.findByRole('listbox', { name: /picker/i });
}

describe('⛔ the picker', () => {
  it('⛔ lists what can be painted, read from the model', async () => {
    const list = await shown();
    expect(callBackend).toHaveBeenCalledWith('arrangement_palette');
    const options = await within(list).findAllByRole('option');
    expect(options.map((option) => option.textContent)).toEqual([
      expect.stringContaining('Beat'),
      expect.stringContaining('Hook'),
      expect.stringContaining('Vox'),
    ]);
  });

  it('⛔ a press picks one: it is shown current, and the paint tool is chosen', async () => {
    const list = await shown();
    const hook = await within(list).findByRole('option', { name: /Hook/ });
    act(() => {
      fireEvent.click(hook);
    });
    expect(hook).toHaveAttribute('aria-selected', 'true');
    expect(usePicker.getState().current).toBe('pattern:hook');
    expect(useArrangement.getState().tool).toBe('paint');
  });

  it('⛔ the keyboard reaches every entry and picks with Enter', async () => {
    const list = await shown();
    await within(list).findAllByRole('option');
    // ⚠ One press at a time, as a hand gives them.
    for (const key of ['ArrowDown', 'ArrowDown', 'Enter']) {
      act(() => {
        list.focus();
        fireEvent.keyDown(list, { key });
      });
    }
    expect(usePicker.getState().current).toBe('audio:vox-clip');
    for (const key of ['Home', ' ']) {
      act(() => {
        fireEvent.keyDown(list, { key });
      });
    }
    expect(usePicker.getState().current).toBe('rack:beat');
  });

  // ⛔⛔ R2-4 (488.2): the length was counted in QUARTER notes over the numerator, so a bar
  // of 6/8 (three quarters) read as half a bar, and one of 2/2 as two.
  it.each([
    [6, 8, 3],
    [2, 2, 4],
    [7, 8, 3.5],
  ])('⛔ a one-bar entry reads one bar in %i/%i', async (numerator, denominator, quarters) => {
    act(() => {
      useArrangement.setState({
        view: emptyView({ timeSigMap: [{ tick: 0, numerator, denominator }] }),
      });
    });
    const ppq = useArrangement.getState().view!.ppq;
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'arrangement_palette'
          ? { items: [{ ...ITEMS[1]!, lengthTicks: ppq * quarters }] }
          : undefined,
      ),
    );
    const list = await shown();
    const hook = await within(list).findByRole('option', { name: /Hook/ });
    expect(hook).toHaveTextContent('Bars: 1');
    expect(hook.textContent).not.toMatch(/Bars: 1\.|Bars: 0|Bars: 2/u);
  });

  it('⚠ says what to do when there is nothing to paint yet', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'arrangement_palette' ? { items: [] } : undefined),
    );
    render(<ClipPicker />);
    expect(await screen.findByTestId('arrangement-picker-empty')).toBeInTheDocument();
  });

  it('⛔ the toolbar toggle hides it and brings it back', async () => {
    render(<Arrangement />);
    expect(await screen.findByTestId('arrangement-picker')).toBeInTheDocument();
    const toggle = screen.getByTestId('arrangement-picker-toggle');
    expect(toggle).toHaveAttribute('aria-pressed', 'true');
    act(() => {
      fireEvent.click(toggle);
    });
    expect(screen.queryByTestId('arrangement-picker')).toBeNull();
    act(() => {
      fireEvent.click(toggle);
    });
    expect(screen.getByTestId('arrangement-picker')).toBeInTheDocument();
  });
});
