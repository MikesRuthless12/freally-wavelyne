/**
 * ⛔ **The hit-readiness grade, as an Wavelyne panel** (TASK-364): drawn from
 * the bridge's `song_craft` answer — the letter, the score and every check
 * with its weight; the empty states, which say what to do; the drops, as
 * advice; and the floating layer the View menu opens, which asks the bridge
 * when it opens and closes on its ✕ or `Esc`.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';
import type { Check, CheckId, Group } from '../../../bindings/score';
import type { SongCraft } from '../../lib/bridge-types';
import type * as IpcModule from '../../lib/ipc';
import { followGrade, openGrade, useGrade } from '../../state/grade';
import { FloatingGrade, GradePanel } from './GradePanel';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

// ⚠ Only `invoke` is replaced: `BridgeRefusal` stays the real class the store tells apart.
vi.mock('../../lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));

/** One check as the bridge answers it. */
function check(
  id: CheckId,
  group: Group,
  weight: number,
  outcome: Check['outcome'],
  found: Record<string, number>,
  missing?: Check['missing'],
): Check {
  const points = outcome === 'pass' ? weight : outcome === 'partly' ? Math.floor(weight / 2) : 0;
  return { id, group, weight, points, outcome, found, ...(missing ? { missing } : {}) };
}

/** ⛔ A bridge answer for the fixture song of `tests/the_score_bridge_grades.rs`. */
const GRADED: SongCraft = {
  grade: {
    score: 64,
    letter: 'D',
    checks: [
      check('hookReturns', 'arrangement', 12, 'miss', { count: 1 }),
      check('chorusEarly', 'arrangement', 10, 'partly', { seconds: 64 }),
      check('introLength', 'arrangement', 8, 'pass', { seconds: 8 }),
      check('variety', 'arrangement', 8, 'pass', { kinds: 4, shared: 3 }),
      check('contrast', 'arrangement', 10, 'partly', {
        count: 1,
        energy: 0,
        register: 0,
        density: -21,
      }),
      check('tempo', 'arrangement', 6, 'notGraded', {}, 'noStyle'),
      check('hookStrength', 'parts', 12, 'pass', { figure: 100, lift: 0 }),
      check('melodyRange', 'parts', 8, 'miss', { span: 4 }),
      check('melodyContour', 'parts', 8, 'partly', { steps: 100, repeats: 0 }),
      check('syllables', 'words', 8, 'notGraded', {}, 'noWords'),
      check('rhyme', 'words', 6, 'notGraded', {}, 'noWords'),
      check('refrain', 'words', 4, 'notGraded', {}, 'noWords'),
    ],
  },
  ungraded: null,
  long: null,
  before: 0,
  sections: [
    { name: 'Intro', kind: 'intro', known: true, firstBar: 0, bars: 4, energy: 1 },
    { name: 'Verse 1', kind: 'verse', known: true, firstBar: 4, bars: 8, energy: 5 },
    { name: 'Breakdown', kind: 'bridge', known: true, firstBar: 12, bars: 4, energy: 2 },
    { name: 'Chorus', kind: 'hook', known: true, firstBar: 16, bars: 8, energy: 4 },
  ],
  parts: [
    { part: 'chords', track: 'Keys' },
    { part: 'melody', track: 'Lead' },
    { part: 'counter', track: 'Strings' },
    { part: 'bass', track: 'Sub' },
    { part: 'drums', track: 'Kit' },
  ],
  words: null,
  title: 'Night Drive',
  drop: { section: 3, named: false, from: 2, to: 4, bringIn: ['bass'], takeOut: ['melody'] },
  dropOuts: [{ before: 3, bar: 15, present: false }],
  sitsOut: true,
};

/** An arrangement with notes and no marker: not graded, and it says how to add sections. */
const UNMARKED: SongCraft = {
  ...GRADED,
  grade: null,
  ungraded: 'noSections',
  sections: [],
  drop: null,
  dropOuts: [],
  sitsOut: null,
};

let stop: () => void = () => undefined;

beforeEach(() => {
  invoke.mockReset();
  useGrade.setState({ open: false, craft: null, refusal: null });
  stop = followGrade();
});

afterEach(() => {
  stop();
});

describe('the hit-readiness grade panel (TASK-364)', () => {
  it('draws the letter, the score and every check with its weight', () => {
    render(<GradePanel craft={GRADED} />);
    expect(screen.getByTestId('grade-letter').textContent).toBe('D');
    expect(screen.getByTestId('grade-score').textContent).toBe('64 / 100');
    expect(screen.getByText('Night Drive')).toBeInTheDocument();
    expect(screen.getAllByTestId(/^grade-check-/)).toHaveLength(12);
    const hook = screen.getByTestId('grade-check-hookReturns');
    expect(hook.dataset.outcome).toBe('miss');
    expect(hook.textContent).toContain('The hook comes 1 time.');
    expect(hook.textContent).toContain('0 of 12');
    expect(hook.textContent).toContain('Bring the hook back three times');
    expect(screen.getByTestId('grade-check-introLength').textContent).toContain('8 of 8');
    expect(screen.getByTestId('grade-check-chorusEarly').textContent).toContain('5 of 10');
    // ⛔ No style, so no range: the tempo check says so, in a DAW's words.
    const tempo = screen.getByTestId('grade-check-tempo');
    expect(tempo.dataset.outcome).toBe('notGraded');
    expect(tempo.textContent).toContain('No tempo range to check against');
    expect(tempo.textContent).not.toMatch(/style/i);
  });

  it('says what it was read from: the sections, the tracks and the words', () => {
    render(<GradePanel craft={GRADED} />);
    expect(screen.getByTestId('grade-section-2').textContent).toContain('Breakdown');
    expect(screen.getByTestId('grade-section-2').textContent).toContain('Bridge');
    expect(screen.getByTestId('grade-section-2').textContent).toContain('bars 13–16');
    expect(screen.getByTestId('grade-section-3').textContent).toContain('energy 4 of 5');
    expect(screen.getByTestId('grade-part-melody').textContent).toContain('Lead');
    expect(screen.getByTestId('grade-words-from').textContent).toBe(
      'No lyric sheet yet, so the word checks are left out.',
    );
  });

  it('gives the drops as advice: where the drop goes, what to change, the drop-outs', () => {
    render(<GradePanel craft={GRADED} />);
    expect(screen.getByTestId('grade-drop').textContent).toBe(
      'A drop could go at “Chorus”, from bar 17: it rises most in energy from the section before it, 2 to 4.',
    );
    expect(screen.getByTestId('grade-drop-bring-in').textContent).toBe('Bring in: Bass.');
    expect(screen.getByTestId('grade-drop-take-out').textContent).toBe('Take out: Melody.');
    expect(screen.getByTestId('grade-drop-out-3').textContent).toBe(
      'Before “Chorus”: a beat of silence at the end of bar 16 lets it land harder.',
    );
    expect(screen.getByTestId('grade-sits-out').textContent).toBe(
      'A part sits out a section between two it plays in.',
    );
  });

  it('⛔ is not graded without sections, and says how to add them', () => {
    render(<GradePanel craft={UNMARKED} />);
    expect(screen.queryByTestId('grade-letter')).toBeNull();
    expect(screen.queryByTestId('grade-drops')).toBeNull();
    const said = screen.getByTestId('grade-ungraded').textContent ?? '';
    expect(said).toContain('Add a marker where each section starts');
    expect(said).toContain('Intro, Verse, Pre-Chorus, Chorus, Bridge or Outro');
    // What it would read is still named.
    expect(screen.getByTestId('grade-part-chords').textContent).toContain('Keys');
  });

  it('⛔ never calls itself a chance on the screen', () => {
    const { unmount } = render(<GradePanel craft={GRADED} />);
    const said = [screen.getByTestId('grade-body').textContent ?? ''];
    unmount();
    render(<GradePanel craft={{ ...UNMARKED, ungraded: 'tooBig' }} />);
    said.push(screen.getByTestId('grade-body').textContent ?? '');
    for (const text of said.map((s) => s.toLowerCase())) {
      for (const word of ['probab', 'chance', 'odds', 'predict', 'likely', 'forecast'])
        expect(text).not.toContain(word);
    }
  });
});

describe('the grade’s floating layer (TASK-364)', () => {
  it('draws nothing until opened, then asks song_craft and draws the answer', async () => {
    invoke.mockResolvedValue(GRADED);
    render(<FloatingGrade />);
    expect(screen.queryByTestId('grade-panel')).toBeNull();
    expect(invoke).not.toHaveBeenCalled();
    act(() => openGrade());
    expect(screen.getByTestId('grade-panel')).toBeInTheDocument();
    await waitFor(() => expect(screen.getByTestId('grade-letter').textContent).toBe('D'));
    expect(invoke).toHaveBeenCalledWith('song_craft');
  });

  it('closes on its ✕ and on Esc', async () => {
    invoke.mockResolvedValue(GRADED);
    render(<FloatingGrade />);
    act(() => openGrade());
    await waitFor(() => screen.getByTestId('grade-letter'));
    fireEvent.click(screen.getByTestId('grade-close'));
    expect(screen.queryByTestId('grade-panel')).toBeNull();
    act(() => openGrade());
    fireEvent.keyDown(screen.getByTestId('grade-close'), { key: 'Escape' });
    expect(screen.queryByTestId('grade-panel')).toBeNull();
  });

  it('⛔ closes with Esc wherever focus is, and the key is the grade’s alone', async () => {
    // ▶ Review, 2026-10-30 (C-1): Esc was heard only on the layer, which never
    // holds focus — View ▸ hands focus back to the menu button — so it went
    // to the window's dispatcher and cleared the arrangement's selection,
    // and the grade stayed open.
    invoke.mockResolvedValue(GRADED);
    render(<FloatingGrade />);
    act(() => openGrade());
    await waitFor(() => screen.getByTestId('grade-letter'));
    const dispatcher = vi.fn((event: KeyboardEvent) => event.defaultPrevented);
    window.addEventListener('keydown', dispatcher);
    fireEvent.keyDown(document.body, { key: 'Escape' });
    window.removeEventListener('keydown', dispatcher);
    expect(screen.queryByTestId('grade-panel')).toBeNull();
    expect(dispatcher).toHaveReturnedWith(true);
  });

  it('says why when nothing answers, in the bridge’s own words', async () => {
    const { BridgeRefusal } = await import('../../lib/ipc');
    invoke.mockRejectedValue(
      new BridgeRefusal({ key: 'bridge.unavailable', args: { command: 'song_craft' } }),
    );
    render(<FloatingGrade />);
    act(() => openGrade());
    await waitFor(() =>
      expect(screen.getByTestId('grade-refused').textContent).toBe(
        'Freally Wavelyne could not be asked to do song_craft: nothing answered.',
      ),
    );
  });
});
