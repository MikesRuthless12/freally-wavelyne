/**
 * ⛔⛔ **A CLIP RENAMED AND RECOLOURED FROM ITS MENU** — TASK-437S (FL Studio's playlist renames
 * and colours a clip; the model has had `renameClip` and `setClipColor` since Phase 5 and no
 * control reached either). The clip menu's *Name and colour…* opens a field and the swatches:
 * Enter names it, a swatch colours it, *The track's colour* gives it back — each ONE edit, so one
 * undo. Coverage id: `@arrange.clip-label`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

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

const { ClipMenu } = await import('./ClipMenu');
const { CLIP_COLOURS } = await import('./layout');

const TARGET = {
  clip: 'c1',
  kind: 'midi' as const,
  track: 't1',
  fromTick: 0,
  toTick: 3840,
  muted: false,
  placements: 1,
  name: 'Hook',
  color: null,
  x: 40,
  y: 40,
};

function edits(): { do: string; [key: string]: unknown }[] {
  return callBackendResult.mock.calls
    .filter(([command]) => command === 'arrangement_edit')
    .map(([, args]) => (args as { edit: { do: string } }).edit);
}

function open(): void {
  render(<ClipMenu target={TARGET} onClose={() => undefined} />);
  act(() => {
    fireEvent.click(screen.getByTestId('clip-menu-label'));
  });
}

beforeEach(() => {
  callBackendResult.mockClear();
});

describe('⛔ the clip’s name and colour', () => {
  it('⛔ Enter in the field renames the clip, one edit', () => {
    open();
    const field = screen.getByTestId('clip-label-name');
    expect(field).toHaveValue('Hook');
    act(() => {
      fireEvent.change(field, { target: { value: 'Verse hook' } });
      fireEvent.keyDown(field, { key: 'Enter' });
    });
    expect(edits()).toEqual([{ do: 'renameClip', clip: 'c1', name: 'Verse hook' }]);
  });

  it('⚠ an unchanged or empty name sends nothing', () => {
    open();
    const field = screen.getByTestId('clip-label-name');
    act(() => {
      fireEvent.change(field, { target: { value: '   ' } });
      fireEvent.keyDown(field, { key: 'Enter' });
    });
    expect(edits()).toEqual([]);
  });

  it('⛔ a swatch colours the clip, and the track’s colour gives it back', () => {
    open();
    act(() => {
      fireEvent.click(screen.getByTestId('clip-label-colour-3'));
    });
    // ⚠ The colour closed the dialog; the menu (left open by this test's parent) opens it again.
    act(() => {
      fireEvent.click(screen.getByTestId('clip-menu-label'));
    });
    act(() => {
      fireEvent.click(screen.getByTestId('clip-label-colour-track'));
    });
    expect(edits()).toEqual([
      { do: 'setClipColor', clip: 'c1', color: CLIP_COLOURS[2] },
      { do: 'setClipColor', clip: 'c1', color: null },
    ]);
  });

  // ⛔⛔ R2-5 (488.2): the dialog focused and SELECTED its field again on every redraw of
  // the menu (its `onClose` is a new function each time), so a redraw while a name was
  // being typed — a peer's edit, the view following the playhead — selected the typing,
  // and the next key replaced it.
  it('⛔ a redraw while the name is typed leaves the typing alone', () => {
    const { rerender } = render(<ClipMenu target={TARGET} onClose={() => undefined} />);
    act(() => {
      fireEvent.click(screen.getByTestId('clip-menu-label'));
    });
    const field = screen.getByTestId<HTMLInputElement>('clip-label-name');
    act(() => {
      fireEvent.change(field, { target: { value: 'Verse' } });
      field.setSelectionRange(5, 5);
    });
    rerender(<ClipMenu target={TARGET} onClose={() => undefined} />);
    expect(field.selectionStart).toBe(5);
    expect(field.selectionEnd).toBe(5);
  });

  // ⛔⛔ R2-5 (488.2): *leaving it names the clip* — but a press outside closed the dialog
  // first, and an engine that fires no blur on the field it removes dropped what was typed.
  it('⛔ a press outside keeps the name typed', () => {
    open();
    const field = screen.getByTestId('clip-label-name');
    act(() => {
      fireEvent.change(field, { target: { value: 'Outro' } });
    });
    act(() => {
      fireEvent.pointerDown(document.body);
    });
    expect(screen.queryByTestId('clip-label')).toBeNull();
    expect(edits()).toEqual([{ do: 'renameClip', clip: 'c1', name: 'Outro' }]);
  });

  // ⛔⛔ R2-6 (488.2): the field has the focus from the moment the dialog opens, and the
  // layer's Escape stands aside for a key typed in a text field — so Escape never closed it.
  it('⛔ Escape in the field closes the dialog and keeps the old name', () => {
    open();
    const field = screen.getByTestId('clip-label-name');
    act(() => {
      fireEvent.change(field, { target: { value: 'Bridge' } });
      fireEvent.keyDown(field, { key: 'Escape' });
    });
    expect(screen.queryByTestId('clip-label')).toBeNull();
    act(() => {
      fireEvent.blur(field);
    });
    expect(edits()).toEqual([]);
  });

  it('⛔ every swatch is named', () => {
    open();
    const group = screen.getByRole('group', { name: /colour/i });
    for (const swatch of group.querySelectorAll('button')) {
      expect(swatch.getAttribute('aria-label')).toBeTruthy();
    }
  });
});
