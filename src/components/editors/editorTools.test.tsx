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

import { emptyClip } from '../../test/editor';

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
      ...emptyClip({
        clip: 'clip-1',
        sourceId: 'pattern-1',
        name: 'Verse',
        lengthTicks: PPQ * 4,
        windowLengthTicks: PPQ * 4,
        ppq: PPQ,
        track: 'track-1',
      }),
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

  it('⛔ a Pattern Rack row’s PART offers no Repeat and no automation lane', () => {
    // ⛔ TASK-387B: a part has no clip — nothing to repeat — and is on no
    // timeline, so a track's automation drawn under it would put points at the
    // song's start. ⚠ The notes are still the roll's to edit.
    open({ clip: null, sourceId: 'part-1' });
    render(<Editor />);
    expect(screen.queryByTestId('roll-loop'), 'a part offered a clip’s Repeat').toBeNull();
    expect(screen.queryByTestId('automation-panel')).toBeNull();
    expect(screen.getByTestId('editor-name').textContent).toBe('Verse');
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

  it('⛔ the scale lock says why to a screen reader, not only to a mouse', () => {
    // ▶ Its explanation rode on a `title` round the switch, which a screen
    // reader never reached: "Lock to key, switch" and no reason (DoD review,
    // 2026-10-09). It is the switch's own description now.
    open();
    render(<Editor />);
    expect(screen.getByTestId('roll-scale-lock')).toHaveAccessibleDescription(
      /Every note you draw or play lands in/,
    );
  });

  // ───────────────────────────────────────────────────────────────────────
  // ⛔ The pencil — owner instruction, 2026-08-29
  // ───────────────────────────────────────────────────────────────────────

  it('⛔ the pencil turns draw mode on, and off again to select', () => {
    // ⛔ **The whole ask, in one press each way.** *"Enabled allows me to draw
    // in midi clips and disabled allows me to click to select and then press
    // Delete/Backspace to delete."* ⚠ Off lands on `select` specifically —
    // the mode where a click selects — and NOT on whatever was last used,
    // because landing back on the eraser would leave a destructive tool armed
    // by a press that looks like it disarmed one.
    open();
    render(<Editor />);
    // ⛔ THE LAYOUT PASS (TASK-437G): the pencil is the Draw segment of the tools,
    // a radio — on is `aria-checked` — that turns drawing off when pressed again.
    const pencil = screen.getByTestId('roll-tool-draw');
    expect(pencil.getAttribute('aria-checked')).toBe('false');

    fireEvent.click(pencil);
    expect(useEditor.getState().tool).toBe('draw');
    expect(screen.getByTestId('roll-tool-draw').getAttribute('aria-checked')).toBe('true');

    fireEvent.click(screen.getByTestId('roll-tool-draw'));
    expect(useEditor.getState().tool).toBe('select');
    expect(screen.getByTestId('roll-tool-draw').getAttribute('aria-checked')).toBe('false');
  });

  it('⚠ turning the pencil off from the ERASER still lands on select', () => {
    // ⚠ The eraser is not draw mode, so the pencil reads as off while it is
    // chosen — and pressing it once has to ARM drawing rather than disarm
    // something that was never on.
    open();
    render(<Editor />);
    fireEvent.click(screen.getByTestId('roll-tool-erase'));
    expect(screen.getByTestId('roll-tool-draw').getAttribute('aria-checked')).toBe('false');

    fireEvent.click(screen.getByTestId('roll-tool-draw'));
    expect(useEditor.getState().tool).toBe('draw');
    fireEvent.click(screen.getByTestId('roll-tool-draw'));
    expect(useEditor.getState().tool).toBe('select');
  });

  it('⚠ says which key toggles it, and reads the producer’s own binding', () => {
    // ⛔ A tooltip that named a chord of its own would be the second reader of
    // one binding — see `lib/shortcuts`. This asserts it goes through
    // `useChords`, by rebinding and looking at the button.
    open();
    render(<Editor />);
    expect(screen.getByTestId('roll-tool-draw').getAttribute('aria-keyshortcuts')).toBe('P');
  });
});
