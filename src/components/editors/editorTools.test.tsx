/**
 * ⛔ **The editor's toolbar, as a producer presses it.**
 *
 * ⚠ The panels underneath it — the piano roll, the drum grid, the automation
 * lane — each have their own tests. This is the row above them, and it exists
 * because a control that is built, wired and never rendered is trap 8 with the
 * paint still wet.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { EditorView } from '../../bindings/EditorView';
import { Editor } from './Editor';
import { resetEditorForTest, useEditor } from '../../state/editor';

const sent: unknown[] = [];

vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    if (name === 'editor_edit') sent.push(args.edit);
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

const PPQ = 960;

function open(over: Partial<EditorView> = {}): void {
  useEditor.setState({
    view: {
      clip: 'clip-1',
      sourceId: 'pattern-1',
      name: 'Verse',
      lengthTicks: PPQ * 4,
      windowStartTick: 0,
      windowLengthTicks: PPQ * 4,
      looping: false,
      resolved: [],
      ppq: PPQ,
      scale: { root: 0, kind: 'major' },
      notes: [],
      ccLanes: [],
      truncated: false,
      track: 'track-1',
      drumKit: false,
      drumLanes: [],
      automation: [],
      automationMode: 'read',
      katas: [],
      ...over,
    },
    selection: [],
    problem: undefined,
  });
}

describe("the editor's toolbar", () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  it('⛔ turns the clip repeat on — the field nothing could set', () => {
    // ⛔ **Trap 10, closed.** `Clip::loop_enabled` has existed since Phase 3 and
    // the arrangement has drawn its repeat marks since Phase 4, while no gesture
    // anywhere in the product could turn it on. A pattern repeats exactly as a
    // sample does, so this is the same operation the audio editor sends.
    open();
    render(<Editor />);
    expect(screen.getByTestId('roll-loop').getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(screen.getByTestId('roll-loop'));
    expect(sent).toEqual([{ do: 'setRepeat', clip: 'clip-1', on: true }]);
  });

  it('⚠ and off again, rather than only ever on', () => {
    open({ looping: true });
    render(<Editor />);
    expect(screen.getByTestId('roll-loop').getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(screen.getByTestId('roll-loop'));
    expect(sent).toEqual([{ do: 'setRepeat', clip: 'clip-1', on: false }]);
  });

  it('⚠ addresses the clip that is open, not whichever was first', () => {
    // ⚠ The failure this catches is a hard-coded id, which looks completely
    // right until a producer opens a second clip.
    open({ clip: 'clip-9' });
    render(<Editor />);
    fireEvent.click(screen.getByTestId('roll-loop'));
    expect(sent).toEqual([{ do: 'setRepeat', clip: 'clip-9', on: true }]);
  });
});
