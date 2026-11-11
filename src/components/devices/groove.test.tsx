/**
 * ⛔⛔ **WAVELYNE GROOVE'S FACE** — TASK-447: a feel from the library loaded into Custom (and
 * Feel A turned to it), the controls saved as a feel of your own, and the open clip printed —
 * each through its own command, and the print refused in words with no clip open.
 */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { callBackend } from '../../lib/backend';
import { useEditor } from '../../state/editor';
import { CUSTOM_FEEL, GrooveFace } from './GrooveFace';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const LIBRARY = [
  {
    id: 'grid-tight',
    name: 'Grid Tight',
    genre: ['utility'],
    factory: true,
    reviewed: false,
    problem: null,
  },
  { id: 'my-late', name: 'My Late', genre: [], factory: false, reviewed: true, problem: null },
];

beforeEach(() => {
  vi.mocked(callBackend).mockImplementation((command: string) => {
    const answers: Record<string, unknown> = {
      groove_library: LIBRARY,
      groove_feel: 'format_version = 1',
      groove_set_custom: { seam: undefined, panel: null },
      groove_save_current: LIBRARY[1],
      groove_print: undefined,
    };
    return Promise.resolve(answers[command] as never);
  });
});

afterEach(() => {
  vi.clearAllMocks();
  useEditor.setState({ view: undefined });
});

async function shown() {
  render(<GrooveFace track="t1" device="d1" lookahead={3} />);
  await act(async () => {
    await Promise.resolve();
  });
}

describe('Wavelyne Groove’s face', () => {
  it('⛔ loads a feel from the library into Custom and turns Feel A to it, in ONE call (one undo)', async () => {
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('groove-library'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByRole('option', { name: /My Late/ }));
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('groove_feel', { id: 'my-late' });
    expect(callBackend).toHaveBeenCalledWith('groove_set_custom', {
      track: 't1',
      device: 'd1',
      text: 'format_version = 1',
      param: 0,
      value: CUSTOM_FEEL,
    });
    // ⚠ The knob is turned in the same operation, never by a second write of the face's own
    // (it has no way to turn a knob: the panel's `onParam` is not handed to it).
    expect(vi.mocked(callBackend).mock.calls.map(([command]) => command)).toEqual([
      'groove_library',
      'groove_feel',
      'groove_set_custom',
    ]);
  });

  it('⛔ saves what the controls play as a feel of your own', async () => {
    await shown();
    fireEvent.change(screen.getByTestId('groove-name'), { target: { value: 'My Late' } });
    await act(async () => {
      fireEvent.click(screen.getByTestId('groove-save'));
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('groove_save_current', {
      track: 't1',
      device: 'd1',
      name: 'My Late',
    });
    expect(screen.getByTestId('groove-said').textContent).toContain('My Late');
  });

  it('⛔ prints only an open clip, and says why it cannot otherwise', async () => {
    await shown();
    expect(screen.getByTestId('groove-print')).toBeDisabled();
    expect(screen.getByTestId('groove-live-note').textContent).toContain('20');
    useEditor.setState({ view: { clip: 'c1' } as never });
    await act(async () => {
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByTestId('groove-print'));
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('groove_print', { clip: 'c1', device: 'd1' });
  });
});
