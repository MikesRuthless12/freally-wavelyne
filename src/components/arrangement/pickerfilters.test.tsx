/**
 * ⛔⛔ **THE PICKER'S FILTERS, SORT AND PREVIEW** — TASK-437S (FL Studio's picker panel, by
 * function: *All* or *Unused* clips, a type, a sort; and a press to hear one). The type and the
 * sort are dropdowns, *Unused only* a toggle; *Hear it* auditions the entry the arrows are on
 * through the browser's preview voice (`preview_palette`) — nothing placed. Coverage id:
 * `@arrange.picker-filters`.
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
const { resetPickerForTest } = await import('../../state/picker');
const { ClipPicker } = await import('./ClipPicker');

function item(kind: PaletteItem['kind'], id: string, name: string, bars: number, uses: number) {
  return {
    kind,
    id,
    name,
    lengthTicks: FIXTURE_BAR * bars,
    tracks: kind === 'rack' ? ['t1'] : [],
    sources: [id],
    placements: uses,
  } satisfies PaletteItem;
}

const ITEMS: PaletteItem[] = [
  item('rack', 'beat', 'Beat', 2, 2),
  item('pattern', 'hook', 'Hook', 2, 0),
  item('pattern', 'arp', 'Arp', 1, 3),
  item('audio', 'vox-clip', 'Vox', 4, 1),
];

async function picker(): Promise<HTMLElement> {
  callBackend.mockImplementation((command: string) =>
    Promise.resolve(command === 'arrangement_palette' ? { items: ITEMS } : undefined),
  );
  act(() => {
    useArrangement.setState({ view: emptyView({ clipRevision: 'r1' }) });
  });
  render(<ClipPicker />);
  await act(async () => {
    await Promise.resolve();
  });
  return screen.getByTestId('arrangement-picker');
}

/** The names the list shows, in order. */
function listed(panel: HTMLElement): string[] {
  return [...within(panel).getAllByRole('option')]
    .filter((option) => option.closest('[data-testid="arrangement-picker"]') !== null)
    .map((option) => option.querySelector('.wavelyne-arr-picker-name')?.textContent ?? '');
}

function choose(dropdown: string, label: string): void {
  act(() => {
    fireEvent.click(screen.getByTestId(dropdown));
  });
  act(() => {
    fireEvent.click(
      within(screen.getByTestId(`${dropdown}-list`)).getByRole('option', { name: label }),
    );
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetPickerForTest();
  callBackend.mockReset();
});

afterEach(() => {
  resetArrangementForTest();
  resetPickerForTest();
});

describe('⛔ the picker’s filters and sort', () => {
  it('⛔ a type shows only its entries', async () => {
    const panel = await picker();
    expect(listed(panel)).toEqual(['Beat', 'Hook', 'Arp', 'Vox']);
    choose('arrangement-picker-filter', 'Patterns');
    expect(listed(panel)).toEqual(['Hook', 'Arp']);
  });

  it('⛔ Unused only shows what is in no arrangement yet', async () => {
    const panel = await picker();
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-picker-unused'));
    });
    expect(screen.getByTestId('arrangement-picker-unused')).toHaveAttribute('aria-pressed', 'true');
    expect(listed(panel)).toEqual(['Hook']);
  });

  it('⛔ sorts by name, by length and by use', async () => {
    const panel = await picker();
    choose('arrangement-picker-sort', 'By name');
    expect(listed(panel)).toEqual(['Arp', 'Beat', 'Hook', 'Vox']);
    choose('arrangement-picker-sort', 'By length');
    expect(listed(panel)).toEqual(['Arp', 'Beat', 'Hook', 'Vox']);
    choose('arrangement-picker-sort', 'By use');
    expect(listed(panel)).toEqual(['Arp', 'Beat', 'Vox', 'Hook']);
  });
});

describe('⛔ preview from the list', () => {
  it('⛔ Hear it auditions the entry the arrows are on, and places nothing', async () => {
    const panel = await picker();
    const list = within(panel).getByRole('listbox');
    act(() => {
      fireEvent.keyDown(list, { key: 'End' });
    });
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-picker-hear'));
    });
    expect(callBackend).toHaveBeenCalledWith('preview_palette', { kind: 'audio', id: 'vox-clip' });
    expect(callBackend.mock.calls.some(([command]) => command === 'arrangement_edit')).toBe(false);
  });
});
