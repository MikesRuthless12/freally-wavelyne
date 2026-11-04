/**
 * ⛔ **Show me's controls** — Phase M5, TASK-403 (the stage plays a step before you do, grading
 * nothing): the speed one of three, a stretch looped by its bars — moved live while it loops — and
 * the way back to the step. Carried from Freally Handscore's `src/components/Lessons/ShowMe.test.tsx`
 * at `7949472`; its speeds are a radio group of keys here, its Loop the lessons' toggle key.
 */

import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { resetLessonsForTest, useLessons, type Preview } from '../../score/state/lessons';
import { ShowMe } from './ShowMe';

const PREVIEW: Preview = {
  item: 'bass/day-027/susanna',
  length: 12480,
  firstBar: 0,
  barTicks: [0, 960, 4800, 8640],
  marks: [],
  bpm: 60,
  speed: 1,
  loop: null,
  view: 'front',
};

const previewSet = vi.fn(async () => {});
const leavePreview = vi.fn(async () => {});

beforeEach(() => {
  previewSet.mockClear();
  leavePreview.mockClear();
  useLessons.setState({ previewSet, leavePreview });
});
afterEach(() => {
  cleanup();
  resetLessonsForTest();
});

describe('Show me (TASK-403)', () => {
  it('plays at one of three speeds', () => {
    render(<ShowMe preview={PREVIEW} />);
    expect(screen.getByTestId('show-me-speed-1').getAttribute('aria-checked')).toBe('true');
    expect(screen.getByTestId('show-me-speed-0.5').getAttribute('aria-checked')).toBe('false');
    expect(screen.getByTestId('show-me-speed-0.75').textContent).toBe('0.75×');
    fireEvent.click(screen.getByTestId('show-me-speed-0.5'));
    expect(previewSet).toHaveBeenCalledWith({ speed: 0.5 });
  });

  it('loops a stretch of bars — the first two after an upbeat at first — and moves it live', () => {
    const { rerender } = render(<ShowMe preview={PREVIEW} />);
    expect(screen.getByTestId<HTMLInputElement>('show-me-from').value).toBe('1');
    expect(screen.getByTestId<HTMLInputElement>('show-me-to').value).toBe('2');
    // Not looping: a new stretch waits for Loop.
    fireEvent.change(screen.getByTestId('show-me-to'), { target: { value: '9' } });
    expect(screen.getByTestId<HTMLInputElement>('show-me-to').value).toBe('3');
    expect(previewSet).not.toHaveBeenCalled();
    // ⛔ The hardware set's rendered switch (`controls/Toggle`), off until it loops.
    expect(screen.getByRole('switch', { name: 'Loop' })).toBe(screen.getByTestId('show-me-loop'));
    expect(screen.getByTestId('show-me-loop').getAttribute('aria-checked')).toBe('false');
    fireEvent.click(screen.getByTestId('show-me-loop'));
    expect(previewSet).toHaveBeenLastCalledWith({ loop: [1, 3] });
    rerender(<ShowMe preview={{ ...PREVIEW, loop: [1, 3] }} />);
    expect(screen.getByTestId('show-me-loop').getAttribute('aria-checked')).toBe('true');
    // Looping: the stretch moved at once; a first bar past the last takes the last along.
    fireEvent.change(screen.getByTestId('show-me-from'), { target: { value: '3' } });
    expect(previewSet).toHaveBeenLastCalledWith({ loop: [3, 3] });
    fireEvent.click(screen.getByTestId('show-me-loop'));
    expect(previewSet).toHaveBeenLastCalledWith({ loop: null });
  });

  it('goes back to the step', () => {
    render(<ShowMe preview={PREVIEW} />);
    expect(screen.getByTestId('show-me').getAttribute('aria-label')).toContain('Show me');
    fireEvent.click(screen.getByTestId('show-me-back'));
    expect(leavePreview).toHaveBeenCalledTimes(1);
  });
});
