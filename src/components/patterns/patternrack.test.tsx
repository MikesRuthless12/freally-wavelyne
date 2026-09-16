/**
 * ⛔⛔ **THE PATTERN RACK, DRIVEN** — OWNER-B3.
 *
 * ▶ Owner instruction, 2026-09-15: *"create different patterns like you can in
 * FL Studio and add as many different patterns as you want and rename the rows
 * in your patterns, and add as many rows to each pattern as you want"*, and
 * *"you should be able to edit each row in the pattern separately"*.
 *
 * # ⛔⛔ THE CASE THAT MATTERS MOST IS THAT IT IS REACHABLE AT ALL
 *
 * ⚠ **`RoomPanel` was written, tested and reachable by nobody** — its `Region`
 * passed no children, and the whole of Phase 9 was invisible while every unit
 * test stayed green. That is the FIFTEENTH recorded instance in this project of
 * a mechanism that is correct with nothing calling it. ▶ So
 * `the_rack_is_reachable_from_the_frame` renders the real `AppFrame` and looks
 * for the rack in it, which is the only kind of check that can see this.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { PatternRackView } from '../../bindings/PatternRackView';

const { asks, reply } = vi.hoisted(() => ({
  asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
  reply: { view: null as PatternRackView | null, error: undefined as string | undefined },
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve(name === 'pattern_rack' ? reply.view : undefined);
  }),
  callBackendResult: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve(
      reply.error === undefined ? { value: undefined } : { error: reply.error },
    );
  }),
  hasBackend: vi.fn(() => true),
}));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

const { PatternRack } = await import('./PatternRack');
const { resetPatternRackForTest, usePatternRack } = await import('../../state/patternrack');

/** A rack with one pattern, two rows, and a spare track to add. */
function aRack(): PatternRackView {
  return {
    patterns: [
      {
        id: 'pattern-1',
        name: 'Verse',
        rows: [
          {
            track: 'track-drums',
            name: 'Drums',
            kind: 'midi',
            devices: 2,
            clip: 'clip-1',
            clipName: 'Drum part',
            choices: [
              { id: 'clip-1', name: 'Drum part' },
              { id: 'clip-2', name: 'Fill' },
            ],
          },
          {
            track: 'track-bass',
            name: 'Bass',
            kind: 'midi',
            devices: 1,
            clip: null,
            clipName: null,
            choices: [{ id: 'clip-3', name: 'Bass part' }],
          },
        ],
      },
    ],
    tracks: [
      { id: 'track-drums', name: 'Drums', kind: 'midi' },
      { id: 'track-bass', name: 'Bass', kind: 'midi' },
      { id: 'track-vox', name: 'Vox', kind: 'audio' },
    ],
    maxRows: 512,
    maxPatterns: 512,
  };
}

/** What `pattern_rack_edit` was asked to do, if anything. */
function edited(): Record<string, unknown> | undefined {
  const ask = asks.find((one) => one.name === 'pattern_rack_edit');
  return ask?.args?.edit as Record<string, unknown> | undefined;
}

/** Renders the rack and waits for the first read to land. */
async function open(): Promise<void> {
  render(<PatternRack />);
  await waitFor(() => {
    expect(screen.getByTestId('pattern-rack')).toBeInTheDocument();
  });
}

describe('⛔ the pattern rack', () => {
  beforeEach(() => {
    asks.length = 0;
    reply.view = aRack();
    reply.error = undefined;
    resetPatternRackForTest();
  });

  it('draws a row per row, with the TRACK’s name and device count', async () => {
    // ⛔ A row IS a track — its name and its chain are the track's, read from
    // the view rather than stored twice.
    await open();
    expect(screen.getByTestId('pattern-row-track-drums')).toBeInTheDocument();
    expect(screen.getByTestId('pattern-row-track-bass')).toBeInTheDocument();
    expect(screen.getByTestId('pattern-row-devices-track-drums').textContent).toContain('2');
  });

  it('⛔⛔ opening a row asks the EDITOR, not a second one of its own', async () => {
    // ⛔ *"Just as detailed as FL Studio or Ableton's editors"* is an argument
    // FOR reuse: the piano roll is already at that depth, so the row opens it.
    // ▶ A second, shallower editor drawn in this panel would be this codebase's
    // signature defect.
    await open();
    fireEvent.click(screen.getByTestId('pattern-row-open-track-drums'));
    await waitFor(() => {
      expect(asks.some((one) => one.name === 'editor_view')).toBe(true);
    });
    const ask = asks.find((one) => one.name === 'editor_view');
    // ⚠ **`ghostOf` rides along from B5-1**, and a clip OPENING always asks for
    // none: `OPENING` resets the choice, so sending the store's current value
    // would draw the previous clip's ghosts for one frame.
    expect(ask?.args).toEqual({ clip: 'clip-1', ghostOf: { of: 'none' } });
  });

  it('⚠ a row with nothing in it cannot be opened', async () => {
    // ▶ There is no material to open, and a button that does nothing is worse
    // than one that is not offered.
    await open();
    expect(screen.getByTestId('pattern-row-open-track-bass')).toBeDisabled();
  });

  it('adds a pattern through the one door', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-add'));
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()?.kind).toBe('addPattern');
  });

  it('adds a row, and offers only tracks that are NOT already rows', async () => {
    // ⚠ The model refuses a second row for one track, so offering one would be
    // a control whose only outcome is a refusal.
    await open();
    const choices = [...screen.getByTestId('pattern-add-row').querySelectorAll('option')].map(
      (option) => option.getAttribute('value'),
    );
    expect(choices).toEqual(['', 'track-vox']);

    fireEvent.change(screen.getByTestId('pattern-add-row'), { target: { value: 'track-vox' } });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()).toEqual({
      kind: 'addRow',
      pattern: 'pattern-1',
      track: 'track-vox',
    });
  });

  it('removes a row through the one door', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-row-remove-track-bass'));
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()).toEqual({
      kind: 'removeRow',
      pattern: 'pattern-1',
      track: 'track-bass',
    });
  });

  it('⛔⛔ a row can be GIVEN material — the control that did not exist', async () => {
    // ⛔ **`setRowClip` had a binding, a command, a `gesture` arm and validation
    // — and NO CALLER.** ▶ The signature defect of this codebase, written into
    // the feature meant to demonstrate the opposite: a producer added a row and
    // it said *"Nothing yet"* for ever. ⚠ This is the gate whose absence let
    // that ship.
    await open();
    fireEvent.change(screen.getByTestId('pattern-row-clip-track-bass'), {
      target: { value: 'clip-3' },
    });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()).toEqual({
      kind: 'setRowClip',
      pattern: 'pattern-1',
      track: 'track-bass',
      clip: 'clip-3',
    });
  });

  it('⚠ and EMPTIED again — the way back matters', async () => {
    // ▶ A producer who put the wrong part on a row needs to take it off, and a
    // control that can only fill is half a control.
    await open();
    fireEvent.change(screen.getByTestId('pattern-row-clip-track-drums'), {
      target: { value: '' },
    });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()?.clip).toBeNull();
  });

  it('⚠ a row is offered its OWN track’s material, and nothing else', async () => {
    // ⛔ A row is a track: the pattern chooses which of that instrument's parts
    // it plays. Offering another track's clips would let a producer point the
    // drums row at the bass part by accident.
    await open();
    const options = [
      ...screen.getByTestId('pattern-row-clip-track-bass').querySelectorAll('option'),
    ].map((option) => option.getAttribute('value'));
    expect(options).toEqual(['', 'clip-3']);
  });

  it('⚠ the first row cannot be moved up', async () => {
    await open();
    expect(screen.getByTestId('pattern-row-up-track-drums')).toBeDisabled();
    expect(screen.getByTestId('pattern-row-up-track-bass')).not.toBeDisabled();
  });

  it('renames a pattern on Enter, and abandons it on Escape', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-rename'));
    const field = await screen.findByTestId('pattern-rename-field');

    fireEvent.change(field, { target: { value: 'Chorus' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()).toEqual({
      kind: 'renamePattern',
      pattern: 'pattern-1',
      name: 'Chorus',
    });

    // ⚠ And Escape writes nothing — a rename a producer changed their mind
    // about must not land.
    asks.length = 0;
    fireEvent.click(screen.getByTestId('pattern-rename'));
    const again = await screen.findByTestId('pattern-rename-field');
    fireEvent.change(again, { target: { value: 'Nope' } });
    fireEvent.keyDown(again, { key: 'Escape' });
    expect(edited()).toBeUndefined();
  });

  it('⛔ a refusal is SHOWN, because every one of them is a sentence', async () => {
    // ▶ *"That track is already a row of this pattern"* is not an error, it is
    // an answer — and swallowing it leaves a control that appears to do nothing.
    reply.error = 'that track is already a row of this pattern';
    await open();
    fireEvent.click(screen.getByTestId('pattern-add'));
    await waitFor(() => {
      expect(screen.getByTestId('pattern-rack-problem')).toBeInTheDocument();
    });
    expect(screen.getByTestId('pattern-rack-problem').textContent).toContain('already a row');
  });

  describe('⛔ the four states, each drawn as itself', () => {
    it('reading — before the first answer', () => {
      // ⚠ The lesson TASK-142 recorded: a read in flight and a project with no
      // patterns are different answers and must not share a picture.
      render(<PatternRack />);
      expect(screen.getByTestId('pattern-rack-reading')).toBeInTheDocument();
    });

    it('empty — a project with no patterns says so, and offers the one gesture', async () => {
      reply.view = { ...aRack(), patterns: [] };
      await open();
      expect(screen.getByTestId('pattern-rack-empty')).toBeInTheDocument();
      expect(screen.getByTestId('pattern-add')).toBeInTheDocument();
    });

    it('a pattern with no rows says so rather than drawing an empty list', async () => {
      const view = aRack();
      const first = view.patterns[0];
      if (first === undefined) throw new Error('the fixture lost its pattern');
      reply.view = { ...view, patterns: [{ ...first, rows: [] }] };
      await open();
      expect(screen.getByTestId('pattern-rows-empty')).toBeInTheDocument();
      expect(screen.queryByTestId('pattern-rows')).toBeNull();
    });

    it('populated — rows, and no empty state', async () => {
      await open();
      expect(screen.getByTestId('pattern-rows')).toBeInTheDocument();
      expect(screen.queryByTestId('pattern-rows-empty')).toBeNull();
      expect(screen.queryByTestId('pattern-rack-empty')).toBeNull();
    });
  });

  it('⛔ the open pattern is the PAGE’s, and is never committed', async () => {
    // ⚠ `state/across.ts`'s rule: a selection is not project content, it is not
    // in the `.wavelyne`, and a peer does not have one.
    await open();
    asks.length = 0;
    act(() => {
      usePatternRack.setState({ open: null });
    });
    expect(screen.getByTestId('pattern-rack-closed')).toBeInTheDocument();
    expect(asks.some((one) => one.name === 'pattern_rack_edit')).toBe(false);
  });
});
