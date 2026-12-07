/**
 * ⛔ TASK-437T — **the roll's Ctrl+C / Ctrl+X / Ctrl+V** (FL Studio's piano roll's clipboard
 * keys). Scoped to the roll (the editor's region, TASK-437S's `roll` scope): in the roll they
 * copy, cut and paste notes; in the arrangement the same chords are its clips'
 * (`arrangement.copy` / `paste`). Two scopes never overlap — neither shadows the other, and
 * the shortcut table reports no conflict.
 */

import { act, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { EditorEdit } from '../bindings/EditorEdit';
import { emptyClip, fixtureNote } from '../test/editor';

const sent = vi.hoisted(() => [] as EditorEdit[]);

vi.mock('./backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../state/commit', () => ({
  commitSeam: vi.fn((_command: string, args: { edit: EditorEdit }) => {
    sent.push(args.edit);
    return Promise.resolve(true);
  }),
}));

const { actionFor, conflictFor } = await import('./shortcuts');
const { useShortcuts } = await import('./useShortcuts');
const { resetEditorForTest, useEditor } = await import('../state/editor');

const mod = (down: boolean) =>
  /mac/i.test(navigator.platform) ? { metaKey: down } : { ctrlKey: down };

function keydown(init: Partial<KeyboardEventInit>): KeyboardEvent {
  return new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
}

/** A focusable spot in the editor's region, or in the arrangement. */
function inside(where: 'roll' | 'arrangement'): HTMLElement {
  const region = document.createElement('section');
  if (where === 'roll') region.dataset.testid = 'region-editor';
  else region.dataset.shortcutScope = 'arrangement';
  const control = document.createElement('div');
  control.tabIndex = 0;
  region.append(control);
  document.body.append(region);
  return control;
}

function Keys() {
  useShortcuts(true);
  return null;
}

async function settle(): Promise<void> {
  await act(async () => {
    for (let turn = 0; turn < 10; turn += 1) await Promise.resolve();
  });
}

const A = fixtureNote({ id: 'a', startTick: 960, pitch: 60 });
const B = fixtureNote({ id: 'b', startTick: 1_920, pitch: 64 });

beforeEach(() => {
  sent.length = 0;
  resetEditorForTest();
});

afterEach(() => {
  document.body.innerHTML = '';
});

describe("⛔ the roll's clipboard keys", () => {
  it("in the roll, Ctrl+C / X / V are the roll's; in the arrangement, its own", () => {
    const roll = inside('roll');
    const arrangement = inside('arrangement');
    const at = (target: HTMLElement, key: string) => {
      const event = keydown({ key, code: `Key${key.toUpperCase()}`, ...mod(true) });
      Object.defineProperty(event, 'target', { value: target });
      return actionFor(event);
    };
    expect(at(roll, 'c')).toBe('editor.copy');
    expect(at(roll, 'x')).toBe('editor.cut');
    expect(at(roll, 'v')).toBe('editor.paste');
    expect(at(arrangement, 'c')).toBe('arrangement.copy');
    expect(at(arrangement, 'v')).toBe('arrangement.paste');
  });

  it('⛔ neither shadows the other: the table reports no conflict', () => {
    expect(conflictFor('Mod+C', 'editor.copy')).toBeUndefined();
    expect(conflictFor('Mod+V', 'editor.paste')).toBeUndefined();
    expect(conflictFor('Mod+X', 'editor.cut')).toBeUndefined();
  });

  it('copies, cuts and pastes the chosen notes — each cut and paste one edit', async () => {
    act(() => {
      useEditor.setState({ view: emptyClip({ notes: [A, B] }), selection: ['a'] });
    });
    render(<Keys />);
    const roll = inside('roll');
    roll.focus();
    roll.dispatchEvent(keydown({ key: 'c', code: 'KeyC', ...mod(true) }));
    expect(useEditor.getState().clipboard).toHaveLength(1);
    const cut = keydown({ key: 'x', code: 'KeyX', ...mod(true) });
    roll.dispatchEvent(cut);
    await settle();
    expect(cut.defaultPrevented).toBe(true);
    expect(sent).toEqual([{ do: 'removeNotes', source: 'pattern-1', notes: ['a'] }]);
    roll.dispatchEvent(keydown({ key: 'v', code: 'KeyV', ...mod(true) }));
    await settle();
    expect(sent.at(-1)).toMatchObject({ do: 'placeNotes', source: 'pattern-1' });
  });

  it('⚠ with nothing chosen to cut, nor anything copied to paste, the keys are left alone', () => {
    act(() => {
      useEditor.setState({ view: emptyClip({ notes: [A] }), selection: [], clipboard: [] });
    });
    render(<Keys />);
    const roll = inside('roll');
    roll.focus();
    const cut = keydown({ key: 'x', code: 'KeyX', ...mod(true) });
    roll.dispatchEvent(cut);
    const paste = keydown({ key: 'v', code: 'KeyV', ...mod(true) });
    roll.dispatchEvent(paste);
    expect(cut.defaultPrevented).toBe(false);
    expect(paste.defaultPrevented).toBe(false);
    expect(sent).toEqual([]);
  });
});
