/**
 * ⛔⛔ **SEVERAL ARRANGEMENTS IN ONE PROJECT, AND MERGING THEM** — TASK-437S
 * (FL Studio's playlist arrangements, by function). The picker in the toolbar:
 * which arrangement is on the timeline, and its menu — new, copy, rename,
 * delete, merge — each one `arrangements_edit`. Coverage ids:
 * `@arrange.arrangements`, `@arrange.arrangements-merge`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementEntry } from '../../bindings/ArrangementEntry';
import type { SeamState } from '../../bindings/SeamState';
import { emptyView } from '../../test/arrangement';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({} as { value?: unknown; error?: string }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { resetArrangementForTest, useArrangement } = await import('../../state/arrangement');
const { nextName } = await import('../../state/arrangements');
const { ArrangementPicker } = await import('./ArrangementPicker');

const ALBUM = '00000000-0000-4000-8000-00000000000a';
const LIVE = '00000000-0000-4000-8000-00000000000b';

const BOTH: ArrangementEntry[] = [
  { id: ALBUM, name: 'Album', current: true, clips: 4 },
  { id: LIVE, name: 'Live', current: false, clips: 2 },
];

let serial = 1;
/** A seam answer the page absorbs, so a commit reads as landed. */
function answer(): { value: SeamState } {
  serial += 1;
  return {
    value: {
      serial,
      summary: {},
      mixer: { strips: [] },
      arrangement: emptyView({ arrangements: BOTH }),
    } as unknown as SeamState,
  };
}

/** Every `arrangements_edit` sent, in order. */
function edits(): unknown[] {
  return callBackendResult.mock.calls
    .filter(([command]) => command === 'arrangements_edit')
    .map(([, args]) => args);
}

beforeEach(() => {
  resetArrangementForTest();
  callBackend.mockReset();
  callBackend.mockResolvedValue(undefined);
  callBackendResult.mockReset();
  callBackendResult.mockImplementation((command: string) =>
    Promise.resolve(command === 'arrangements_edit' ? answer() : {}),
  );
});

afterEach(() => {
  resetArrangementForTest();
});

async function openMenu(): Promise<void> {
  await act(async () => {
    fireEvent.click(screen.getByTestId('arrangements-menu'));
    await Promise.resolve();
  });
}

async function choose(name: RegExp | string): Promise<void> {
  await act(async () => {
    fireEvent.click(screen.getByRole('menuitem', { name }));
    await Promise.resolve();
    await Promise.resolve();
  });
}

describe('⛔ the arrangement picker', () => {
  it('⛔ a project of one shows its one arrangement, and New makes the second', async () => {
    render(<ArrangementPicker view={emptyView()} />);
    expect(screen.getByTestId('arrangements-picker').textContent).toContain('Arrangement 1');
    await openMenu();
    expect(
      screen
        .getByRole('menuitem', { name: 'Delete this arrangement' })
        .getAttribute('aria-disabled'),
      '⛔ the last arrangement could be deleted',
    ).toBe('true');
    await choose('New arrangement');
    expect(edits()).toEqual([
      {
        edit: { do: 'add', name: 'Arrangement 2', firstName: 'Arrangement 1' },
        firstName: 'Arrangement 1',
      },
    ]);
  });

  it('⛔ choosing another arrangement puts it on the timeline', async () => {
    act(() => {
      useArrangement.setState({ view: emptyView({ arrangements: BOTH }) });
    });
    render(<ArrangementPicker view={emptyView({ arrangements: BOTH })} />);
    const field = screen.getByTestId('arrangements-picker');
    expect(field.textContent).toContain('Album');
    await act(async () => {
      fireEvent.click(field);
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByRole('option', { name: 'Live' }));
      await Promise.resolve();
    });
    expect(edits()).toEqual([{ edit: { do: 'switch', id: LIVE }, firstName: 'Arrangement 1' }]);
  });

  it('⛔⛔ merge copies another arrangement into this one, as one edit', async () => {
    render(<ArrangementPicker view={emptyView({ arrangements: BOTH })} />);
    await openMenu();
    await choose('Merge “Live” into this one');
    expect(edits()).toEqual([{ edit: { do: 'merge', from: LIVE }, firstName: 'Arrangement 1' }]);
    // ⚠ Never into itself: the current one has no merge entry.
    await openMenu();
    expect(screen.queryByRole('menuitem', { name: 'Merge “Album” into this one' })).toBeNull();
  });

  it('⛔ delete puts the next one on the timeline first, then deletes this one', async () => {
    render(<ArrangementPicker view={emptyView({ arrangements: BOTH })} />);
    await openMenu();
    await choose('Delete this arrangement');
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(edits()).toEqual([
      { edit: { do: 'switch', id: LIVE }, firstName: 'Arrangement 1' },
      { edit: { do: 'remove', id: ALBUM }, firstName: 'Arrangement 1' },
    ]);
  });

  it('⛔ copy names the copy after this one', async () => {
    render(<ArrangementPicker view={emptyView({ arrangements: BOTH })} />);
    await openMenu();
    await choose('Copy this arrangement');
    expect(edits()).toEqual([
      {
        edit: { do: 'duplicate', id: ALBUM, name: 'Album (copy)', firstName: 'Arrangement 1' },
        firstName: 'Arrangement 1',
      },
    ]);
  });

  it('⛔ rename is a field: Enter keeps the name, Escape drops it', async () => {
    render(<ArrangementPicker view={emptyView({ arrangements: BOTH })} />);
    await openMenu();
    await choose('Rename this arrangement');
    const field = screen.getByTestId('arrangements-rename');
    expect(field instanceof HTMLInputElement ? field.value : null).toBe('Album');
    fireEvent.keyDown(field, { key: 'Escape' });
    expect(screen.queryByTestId('arrangements-rename')).toBeNull();
    expect(edits()).toEqual([]);

    await openMenu();
    await choose('Rename this arrangement');
    const again = screen.getByTestId('arrangements-rename');
    fireEvent.change(again, { target: { value: 'Record' } });
    await act(async () => {
      fireEvent.keyDown(again, { key: 'Enter' });
      await Promise.resolve();
    });
    expect(edits()).toEqual([
      { edit: { do: 'rename', id: ALBUM, name: 'Record' }, firstName: 'Arrangement 1' },
    ]);
  });

  it('⚠ a new name is never one already in use', () => {
    const named = (number: number): string => `Arrangement ${String(number)}`;
    expect(nextName([], named)).toBe('Arrangement 2');
    expect(nextName([{ name: 'Arrangement 1' }, { name: 'Arrangement 5' }], named)).toBe(
      'Arrangement 6',
    );
  });

  it('⛔⛔ a switch too big for a room is refused in the producer’s language, before it is tried', async () => {
    // ⚠ Rust's keyed refusal (`arrangements::room_refusal`), said through the one door every
    // refusal is (`lib/refusal.ts`).
    const { refusalText } = await import('../../lib/refusal');
    const said = refusalText(
      '{"key":"arrangements.roomTooBig","args":{"changes":"1103","limit":"1024"}}',
    );
    expect(said, '⛔ the refusal reached the producer as a key').not.toContain('roomTooBig');
    expect(said).toContain('1103');
    expect(said).toContain('1024');
    expect(said).toContain('Close the room');
    callBackendResult.mockImplementationOnce(() => Promise.resolve({ error: said }));
    render(<ArrangementPicker view={emptyView({ arrangements: BOTH })} />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('arrangements-picker'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByRole('option', { name: 'Live' }));
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(useArrangement.getState().problem).toBe(said);
  });
});
