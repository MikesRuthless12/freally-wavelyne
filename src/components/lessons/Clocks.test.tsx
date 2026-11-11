/**
 * ⛔ **The lesson clocks' strip is named for what it holds** — C1 (488.2): a reader hears the
 * strip's name once, then each clock by its own. ▶ The strip was named with the middle clock's
 * label, *All lessons*, so a screen reader said "All lessons, group" over *This lesson*, *All
 * lessons* and *Days practised*.
 */

import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import '../../i18n';
import type { CourseView } from '../../score/lib/bridge-types';
import { resetLessonsForTest, useLessons } from '../../score/state/lessons';
import { Clocks } from './Clocks';

afterEach(() => {
  cleanup();
  resetLessonsForTest();
});

describe('the lesson clocks (C1)', () => {
  it('⛔ names the strip for the practice time it shows, never one of its clocks', () => {
    useLessons.setState({
      course: {
        clocks: { perDay: { 1: 125 }, total: 3725, daysPractised: [1, 2] },
      } as unknown as CourseView,
    });
    render(<Clocks day={1} />);
    const strip = screen.getByRole('group', { name: 'Practice time' });
    expect(strip).toBe(screen.getByTestId('lesson-clocks'));
    // Each clock keeps its own label inside it.
    expect(within(strip).getByText('This lesson')).toBeInTheDocument();
    expect(within(strip).getByText('All lessons')).toBeInTheDocument();
    expect(within(strip).getByText('Days practised')).toBeInTheDocument();
  });
});
