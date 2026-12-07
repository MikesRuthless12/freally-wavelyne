// ⛔ TASK-1343 (accessibility, really good): the piano roll says what is selected, so a producer on
// a screen reader hears the note a key moved to — its name, bar, beat and velocity — not only the
// roll's own name.
import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import '../../../i18n';

import { useEditor } from '../../../state/editor';
import { emptyClip, fixtureNote } from '../../../test/editor';
import { FIXTURE_PPQ } from '../../../test/arrangement';
import { NotesSaid } from './NotesSaid';
import { notesSaid } from './noteWords';

const BEAT = FIXTURE_PPQ;
const BAR = BEAT * 4;
// C4 on the third beat of the second bar, struck at 96.
const NOTE = fixtureNote({ id: 'n1', pitch: 60, startTick: BAR + 2 * BEAT, velocity: 96 });
const OTHER = fixtureNote({ id: 'n2', pitch: 64, startTick: 0, velocity: 80 });
const VIEW = emptyClip({ notes: [NOTE, OTHER] });

describe('⛔ what the piano roll says is selected (TASK-1343)', () => {
  afterEach(() => useEditor.setState({ view: undefined, selection: [] }));

  it('says no note is selected', () => {
    expect(notesSaid(VIEW, [], 0, [])).toEqual({ key: 'editor.said.none' });
  });

  it('says one note by its name, bar, beat (counted from one) and velocity', () => {
    expect(notesSaid(VIEW, ['n1'], 0, [])).toEqual({
      key: 'editor.said.one',
      params: { note: 'C4', bar: 2, beat: 3, velocity: 96 },
    });
  });

  it("counts the bar on the song, from the clip's place in it", () => {
    const said = notesSaid(VIEW, ['n1'], 8 * BAR, []);
    expect(said).toEqual({
      key: 'editor.said.one',
      params: { note: 'C4', bar: 10, beat: 3, velocity: 96 },
    });
  });

  it('says how many when there are several, or when the one is not in the view', () => {
    expect(notesSaid(VIEW, ['n1', 'n2'], 0, [])).toEqual({
      key: 'editor.said.many',
      params: { count: 2 },
    });
    expect(notesSaid(VIEW, ['gone'], 0, [])).toEqual({
      key: 'editor.said.many',
      params: { count: 1 },
    });
  });

  it('is a polite live line a screen reader hears, and nobody sees', () => {
    useEditor.setState({
      view: emptyClip({ clip: null, notes: [NOTE, OTHER] }),
      selection: ['n1'],
    });
    render(<NotesSaid />);
    const line = screen.getByTestId('roll-selection-said');
    expect(line.tagName).toBe('OUTPUT');
    expect(line).toHaveClass('wavelyne-visually-hidden');
    expect(line).toHaveTextContent('C4, bar 2 beat 3, velocity 96');
  });
});
