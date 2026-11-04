/**
 * ⛔ **A chart step and a making step** — Phase M5, TASK-401, TASK-402, TASK-406. Carried from
 * Freally Handscore's `src/components/Lessons/Lessons2.test.tsx` at `7949472`:
 *
 * - the Nashville chart (FR-126): the key from its relative major, a box per section, a split bar
 *   and a push;
 * - a making step (FR-127): what Check found, in craft words; ⛔ **a creative target marked
 *   *intended* passes** — never a verdict on taste;
 * - ⛔ Wavelyne's: the step's tool key opens Wavelyne's own tool (TASK-402), the mixer the way its
 *   titlebar key does.
 */

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type { DayView, NumberChartView, StepView } from '../../score/lib/bridge-types';
import type * as IpcModule from '../../score/lib/ipc';
import { resetLessonsForTest, useLessons } from '../../score/state/lessons';
import { MakeStep } from './MakeStep';
import { NumberChart } from './NumberChart';
import type * as LayoutModule from '../../state/layout';

const { invoke, showPanel } = vi.hoisted(() => ({ invoke: vi.fn(), showPanel: vi.fn() }));
vi.mock('../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));
vi.mock('../../state/layout', async (importOriginal) => ({
  ...(await importOriginal<typeof LayoutModule>()),
  showPanel,
}));

afterEach(() => {
  cleanup();
  invoke.mockReset();
  showPanel.mockClear();
  resetLessonsForTest();
});

const CHART: NumberChartView = {
  key: 'Am (C)',
  tempo: 92,
  meter: [4, 4],
  sections: [
    {
      label: 'V',
      bars: [
        { chords: [{ number: '6', quality: '-', push: false, root: 9 }] },
        {
          chords: [
            { number: '4', quality: '', push: true, root: 5 },
            { number: '5', quality: '', bass: '7', push: false, root: 7 },
          ],
        },
      ],
    },
  ],
};

describe('the Nashville chart (FR-126)', () => {
  it('shows the key from its relative major, a box per section, a split bar and a push', () => {
    render(<NumberChart chart={CHART} />);
    expect(screen.getByTestId('number-chart-key').textContent).toBe('Key Am (C)');
    expect(screen.getByTestId('number-chart-first').textContent).toBe('6-');
    const split = screen.getByTestId('number-chart').querySelector('[data-split]');
    expect(split?.textContent).toBe('>45/7');
  });

  it('says when a song has no chords to chart', () => {
    render(<NumberChart chart={null} />);
    expect(screen.getByText('This song has no chords to chart.')).toBeTruthy();
  });
});

const STEP: StepView = {
  kind: 'make',
  text: 'List ten titles.',
  exercise: null,
  view: null,
  slow: false,
  memory: false,
  reps: 0,
  seconds: null,
  item: 'songwriting/day-001/titles',
  tool: 'notebook',
  targets: ['items:10', 'timer'],
  minutes: 5,
  start: null,
  made: false,
  intended: [],
};

const DAY: DayView = {
  course: 'songwriting',
  day: 1,
  title: 'What a song is made of',
  minutes: 30,
  review: false,
  checkpoint: false,
  steps: [STEP],
  exercises: [],
};

describe('a making step (FR-127)', () => {
  it('says what Check found, describes, and passes once the unmet target is marked intended', async () => {
    useLessons.setState({
      day: DAY,
      step: 0,
      take: { kind: 'idle' },
      openedAt: performance.now(),
    });
    const answer = (command: string): unknown => {
      if (command === 'lessons_make_check')
        return {
          found: [
            {
              target: 'items:10',
              pass: true,
              key: 'items',
              args: { found: '10', need: '10' },
              words: [],
              intended: false,
            },
            {
              target: 'timer',
              pass: false,
              key: 'timer',
              args: { found: '1', need: '5' },
              words: [],
              intended: false,
            },
            {
              target: 'peak:hook',
              pass: true,
              key: 'peak',
              args: { kind: 'hook', found: 'verse' },
              words: ['kind', 'found'],
              intended: false,
            },
          ],
          passed: false,
          dayPassed: false,
        };
      if (command === 'lessons_intended') return ['timer'];
      return null;
    };
    invoke.mockImplementation((command: string) => Promise.resolve(answer(command)));
    render(<MakeStep step={STEP} />);
    expect(screen.getByTestId('make-timer').textContent).toMatch(/left$/);
    await act(async () => {
      fireEvent.click(screen.getByTestId('make-check'));
      await Promise.resolve();
    });
    expect(screen.getByTestId('make-found-items:10').textContent).toContain(
      '10 lines on the page; the target is 10.',
    );
    // A section named in a finding is said as the catalog says it.
    expect(screen.getByTestId('make-found-peak:hook').textContent).toContain(
      'The melody’s highest note is in the verse; the target is the chorus.',
    );
    expect(screen.getByTestId('make-result').getAttribute('data-passed')).toBe('false');
    await act(async () => {
      fireEvent.click(screen.getByTestId('make-intended-timer'));
      await Promise.resolve();
    });
    expect(invoke).toHaveBeenCalledWith('lessons_intended', {
      course: 'songwriting',
      day: 1,
      step: 'titles',
      target: 'timer',
      on: true,
    });
    expect(screen.getByTestId('make-result').getAttribute('data-passed')).toBe('true');
  });

  it('⛔ opens Wavelyne’s own tool from its key: the mixer, as its titlebar key does', () => {
    const mixer: StepView = { ...STEP, tool: 'mixer', item: 'mixing/day-001/balance' };
    useLessons.setState({ day: { ...DAY, course: 'mixing', steps: [mixer] }, step: 0 });
    render(<MakeStep step={mixer} />);
    expect(screen.getByTestId('make-tool').textContent).toBe('Mixer');
    fireEvent.click(screen.getByTestId('make-tool'));
    expect(showPanel).toHaveBeenCalledWith('mixer');
    // The notebook is this panel's page, no tool to open; the Song view's tools keep the PDF.
    expect(screen.queryByTestId('make-notebook')).toBeNull();
  });

  it('keeps the portfolio’s lead sheet for a song tool’s step', () => {
    const song: StepView = { ...STEP, tool: 'song', item: 'songwriting/day-001/listen' };
    useLessons.setState({ day: { ...DAY, steps: [song] }, step: 0 });
    render(<MakeStep step={song} />);
    expect(screen.getByTestId('make-portfolio').textContent).toBe('Portfolio PDF');
    expect(screen.getByTestId('make-tool').textContent).toBe('Arrangement');
  });
});
