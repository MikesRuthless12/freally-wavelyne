/**
 * ⛔ **A finger-drumming lesson's pads** — Phase M5, TASK-401 (Handscore's PRD FR-143, FR-156),
 * carried from Freally Handscore's `src/components/Lessons/DrumLesson.test.tsx` at `7949472`: shown
 * only in that course's lessons, the sixteen pads as the controller lays them out — shown only,
 * a click changing nothing — and the run's guide on them: Wait mode's next pads glowing ahead, a
 * wrong one flagged. (Its sequencer did not come: Wavelyne's pattern rack shows the pattern.)
 */

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import '../../i18n';
import type { CourseView } from '../../score/lib/bridge-types';
import { resetLessonsForTest, useLessons, type TakeState } from '../../score/state/lessons';
import { resetFollowForTest, useStageFollow } from '../../stage/follow';
import { DrumLesson } from './DrumLesson';

const lesson = (course: string, open = true, take: TakeState = { kind: 'idle' }) => {
  useLessons.setState({ open, course: { course } as CourseView, take });
};

afterEach(() => {
  cleanup();
  resetLessonsForTest();
  resetFollowForTest();
});

describe('a finger-drumming lesson’s pads (FR-156)', () => {
  it('shows only in the finger-drumming course’s lessons', () => {
    lesson('drumkit');
    render(<DrumLesson />);
    expect(screen.queryByTestId('drum-lesson')).toBeNull();
    cleanup();
    lesson('fingerdrumming', false);
    render(<DrumLesson />);
    expect(screen.queryByTestId('drum-lesson')).toBeNull();
    cleanup();
    lesson('fingerdrumming');
    render(<DrumLesson />);
    expect(screen.getByTestId('drum-lesson')).toBeTruthy();
  });

  it('lays the sixteen pads out as the controller does, the top row first, each named', () => {
    lesson('fingerdrumming');
    render(<DrumLesson />);
    const pads = screen.getByTestId('drum-lesson-pads').querySelectorAll('[role="img"]');
    expect(pads).toHaveLength(16);
    // The top row is pads 13–16; the bottom-left pad is the kick (General MIDI 36).
    expect(pads[0]?.getAttribute('data-testid')).toBe('drum-lesson-pad-12');
    expect(screen.getByTestId('drum-lesson-pad-0').getAttribute('aria-label')).toBe('Pad 1, Kick');
    expect(screen.getByTestId('drum-lesson-pad-2').textContent).toBe('Snare');
  });

  it('is shown only: a click changes nothing', () => {
    lesson('fingerdrumming');
    render(<DrumLesson />);
    const before = useLessons.getState();
    fireEvent.click(screen.getByTestId('drum-lesson-pad-0'));
    expect(useLessons.getState()).toBe(before);
  });

  it('lights Wait mode’s next pads, flags a wrong one, and lights nothing between takes', () => {
    // The kick (36, pad 0) and the closed hat (42, pad 6) next; the snare (38, pad 2) struck wrong.
    lesson('fingerdrumming', true, { kind: 'waiting', next: [36, 42], wrong: 38 });
    render(<DrumLesson />);
    expect(screen.getByTestId('drum-lesson-pad-0').dataset.guide).toBe('true');
    expect(screen.getByTestId('drum-lesson-pad-6').dataset.guide).toBe('true');
    expect(screen.getByTestId('drum-lesson-pad-1').dataset.guide).toBeUndefined();
    expect(screen.getByTestId('drum-lesson-pad-2').dataset.wrong).toBe('true');
    act(() => {
      useLessons.setState({ take: { kind: 'idle' } });
    });
    expect(
      screen.getByTestId('drum-lesson-pads').querySelectorAll('[data-guide], [data-wrong]'),
    ).toHaveLength(0);
  });

  it('⛔ lays the pads out as the stage’s controller does, not the common default (425.2, BR14)', () => {
    // ▶ The stage colours and lights each pad by the layout the bridge planned its fingers on
    // (Settings ▸ MIDI's controller: `stage_get`'s `stand.notes`); the panel always used the
    // common default. With the *Performance* layout the panel named pad 1 the kick and lit it,
    // while the stage's pad 1 is the low tom and the kicks are pads 2 and 3.
    const performance = [45, 36, 36, 41, 39, 38, 38, 37, 46, 42, 42, 46, 49, 50, 47, 51];
    useStageFollow.setState({ stand: { kind: 'pads', notes: performance } });
    lesson('fingerdrumming', true, { kind: 'waiting', next: [36], wrong: 45 });
    render(<DrumLesson />);
    expect(screen.getByTestId('drum-lesson-pad-0').getAttribute('aria-label')).toBe('Pad 1, Tom');
    expect(screen.getByTestId('drum-lesson-pad-1').textContent).toBe('Kick');
    // The kick is due on both its pads, as the stage lights them; the low tom struck is flagged.
    expect(screen.getByTestId('drum-lesson-pad-1').dataset.guide).toBe('true');
    expect(screen.getByTestId('drum-lesson-pad-2').dataset.guide).toBe('true');
    expect(screen.getByTestId('drum-lesson-pad-0').dataset.guide).toBeUndefined();
    expect(screen.getByTestId('drum-lesson-pad-0').dataset.wrong).toBe('true');
  });

  it('⚠ keeps the common default while the stage stands anything but the pads', () => {
    useStageFollow.setState({ stand: { kind: 'kit', leftHanded: false } });
    lesson('fingerdrumming');
    render(<DrumLesson />);
    expect(screen.getByTestId('drum-lesson-pad-0').getAttribute('aria-label')).toBe('Pad 1, Kick');
  });
});
