/**
 * ⛔⛔ **THE ARRANGEMENT'S TOOLS ON FL STUDIO'S LETTERS** — TASK-437S (the owner, 2026-11-04:
 * *FL Studio's letters* for the tools). P draw, B paint, D erase, T mute, S slip, C slice (the
 * blade moved from B), V select; `Ctrl`+`C` / `Ctrl`+`V` copy and paste at the playhead;
 * `Alt`+`←` / `Alt`+`→` the previous and next marker. Through the one table, every conflict
 * settled: the letters and copy/paste answer while the focus is in the arrangement (its scope), so
 * `P` stays the roll's pencil everywhere else and the computer keyboard keeps `S`, `D`, `T`
 * and `C` as notes. Coverage id: `@arrange.tool-keys`.
 */

import { act, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArrangementClip } from '../bindings/ArrangementClip';
import { FIXTURE_BAR, emptyView } from '../test/arrangement';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({} as { value?: unknown; error?: string }),
  ),
}));

vi.mock('./backend', () => ({ callBackend, callBackendResult, hasBackend: vi.fn(() => true) }));

const { actionFor, conflictFor, SHORTCUTS } = await import('./shortcuts');
const { useShortcuts } = await import('./useShortcuts');
const { resetArrangementForTest, useArrangement, SUBTICKS_PER_TICK } =
  await import('../state/arrangement');
const { resetArrangeForTest } = await import('../state/arrange');
const { useMeterState } = await import('../state/meters');

function keydown(init: Partial<KeyboardEventInit>): KeyboardEvent {
  return new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
}

const mod = (down: boolean) =>
  /mac/i.test(navigator.platform) ? { metaKey: down } : { ctrlKey: down };

function clip(id: string, startTick: number): ArrangementClip {
  return {
    id,
    trackId: 't1',
    startTick,
    lengthTicks: FIXTURE_BAR,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId: 'hook',
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

function Keys() {
  useShortcuts(true);
  return null;
}

/** The arrangement's scope, with a focusable control in it — or the editor's region. */
function inside(where: 'arrangement' | 'roll' = 'arrangement'): HTMLElement {
  const region = document.createElement('section');
  if (where === 'roll') region.dataset.testid = 'region-editor';
  else region.dataset.shortcutScope = 'arrangement';
  const control = document.createElement('div');
  control.tabIndex = 0;
  region.append(control);
  document.body.append(region);
  return control;
}

function edits(): { do: string; [key: string]: unknown }[] {
  return callBackendResult.mock.calls
    .filter(([command]) => command === 'arrangement_edit')
    .map(([, args]) => (args as { edit: { do: string } }).edit);
}

beforeEach(() => {
  resetArrangementForTest();
  resetArrangeForTest();
  callBackendResult.mockClear();
  callBackend.mockClear();
});

afterEach(() => {
  document.querySelectorAll('section').forEach((node) => {
    node.remove();
  });
});

describe('⛔ the table', () => {
  it.each([
    ['p', 'KeyP', 'arrangement.draw'],
    ['b', 'KeyB', 'arrangement.paint'],
    ['d', 'KeyD', 'arrangement.erase'],
    ['t', 'KeyT', 'arrangement.mute'],
    ['s', 'KeyS', 'arrangement.slip'],
    ['c', 'KeyC', 'arrangement.blade'],
    ['v', 'KeyV', 'arrangement.pointer'],
    ['y', 'KeyY', 'arrangement.audition'],
  ])('⛔ %s is %s in the arrangement', (key, code, id) => {
    const event = keydown({ key, code });
    inside().dispatchEvent(event);
    expect(actionFor(event)).toBe(id);
  });

  it('⛔ P is still the roll’s pencil outside the arrangement, in the editor too', () => {
    for (const target of [document.body, inside('roll')]) {
      const event = keydown({ key: 'p', code: 'KeyP' });
      target.dispatchEvent(event);
      expect(actionFor(event)).toBe('editor.pencil');
    }
  });

  it('⛔ outside the arrangement S, D, T and C are nobody’s, so the computer keyboard plays them', () => {
    for (const [key, code] of [
      ['s', 'KeyS'],
      ['d', 'KeyD'],
      ['t', 'KeyT'],
      ['c', 'KeyC'],
    ] as const) {
      const event = keydown({ key, code });
      document.body.dispatchEvent(event);
      expect(actionFor(event), key).toBeUndefined();
    }
  });

  it('⛔ copy, paste and the marker jumps', () => {
    const at = (init: Partial<KeyboardEventInit>) => {
      const event = keydown(init);
      inside().dispatchEvent(event);
      return actionFor(event);
    };
    expect(at({ key: 'c', code: 'KeyC', ...mod(true) })).toBe('arrangement.copy');
    expect(at({ key: 'v', code: 'KeyV', ...mod(true) })).toBe('arrangement.paste');
    expect(at({ key: 'ArrowLeft', code: 'ArrowLeft', altKey: true })).toBe(
      'arrangement.markerPrevious',
    );
    expect(at({ key: 'ArrowRight', code: 'ArrowRight', altKey: true })).toBe(
      'arrangement.markerNext',
    );
  });

  it('⛔ no new key is silently shadowed', () => {
    for (const id of [
      'arrangement.draw',
      'arrangement.paint',
      'arrangement.erase',
      'arrangement.mute',
      'arrangement.slip',
      'arrangement.audition',
      'arrangement.blade',
      'arrangement.copy',
      'arrangement.paste',
      'arrangement.markerPrevious',
      'arrangement.markerNext',
    ] as const) {
      const chord = SHORTCUTS.find((shortcut) => shortcut.id === id)?.chord ?? '';
      expect(conflictFor(chord, id), `${id} on ${chord}`).toBeUndefined();
    }
  });
});

describe('⛔ the dispatcher', () => {
  it.each([
    ['p', 'KeyP', 'draw'],
    ['b', 'KeyB', 'paint'],
    ['d', 'KeyD', 'erase'],
    ['t', 'KeyT', 'mute'],
    ['s', 'KeyS', 'slip'],
    ['c', 'KeyC', 'blade'],
    ['y', 'KeyY', 'audition'],
  ])('⛔ %s chooses the %s tool', (key, code, tool) => {
    render(<Keys />);
    const control = inside();
    act(() => {
      fireEvent.keyDown(control, { key, code });
    });
    expect(useArrangement.getState().tool).toBe(tool);
  });

  it('⚠ an arrangement letter pressed in the editor leaves the arrangement’s tool alone', () => {
    render(<Keys />);
    const control = inside('roll');
    act(() => {
      fireEvent.keyDown(control, { key: 'd', code: 'KeyD' });
    });
    expect(useArrangement.getState().tool).toBe('pointer');
  });

  it('⛔ Ctrl+C copies the selection and Ctrl+V pastes it at the playhead, one edit', () => {
    render(<Keys />);
    act(() => {
      useArrangement.setState({
        view: emptyView(),
        clips: [clip('a', 0), clip('b', FIXTURE_BAR)],
        selection: ['a', 'b'],
        snap: 'bar',
      });
      useMeterState.setState({
        snapshot: { transport: { position: FIXTURE_BAR * 4 * SUBTICKS_PER_TICK } },
      } as never);
    });
    const control = inside();
    act(() => {
      fireEvent.keyDown(control, { key: 'c', code: 'KeyC', ...mod(true) });
    });
    act(() => {
      fireEvent.keyDown(control, { key: 'v', code: 'KeyV', ...mod(true) });
    });
    expect(edits()).toEqual([
      {
        do: 'copyClips',
        moves: [
          { clip: 'a', track: 't1', startTick: FIXTURE_BAR * 4 },
          { clip: 'b', track: 't1', startTick: FIXTURE_BAR * 5 },
        ],
      },
    ]);
  });

  it('⛔ Alt+→ takes the playhead to the next marker', () => {
    render(<Keys />);
    act(() => {
      useArrangement.setState({
        view: emptyView({
          markers: [
            { tick: FIXTURE_BAR, name: 'Verse', color: 0 },
            { tick: FIXTURE_BAR * 3, name: 'Hook', color: 0 },
          ],
        }),
      });
      useMeterState.setState({
        snapshot: { transport: { position: FIXTURE_BAR * 2 * SUBTICKS_PER_TICK } },
      } as never);
    });
    act(() => {
      fireEvent.keyDown(document.body, { key: 'ArrowRight', code: 'ArrowRight', altKey: true });
    });
    expect(callBackend).toHaveBeenCalledWith('transport_locate', {
      subticks: FIXTURE_BAR * 3 * SUBTICKS_PER_TICK,
    });
  });
});
