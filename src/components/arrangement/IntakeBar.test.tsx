/**
 * ⛔⛔ **THE IMPORT'S BAR, ON WAVELYNE'S KIT** — TASK-362, TASK-353.
 *
 * ▶ Handscore's `ImportOverlay` showed a file being read, how far, and a Cancel
 * that left the stage as it was. Here: the same, beside the clip conversion's
 * bar, on Wavelyne's own command key; then what the import found, or why it
 * did not come in — and nothing at all when there is nothing to say.
 */

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { resetIntakeForTest, useIntake } from '../../state/intake';

import { IntakeBar } from './IntakeBar';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string) => Promise.resolve(undefined)),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

beforeEach(() => {
  resetIntakeForTest();
  callBackend.mockClear();
});
afterEach(() => cleanup());

describe('the import’s bar', () => {
  it('draws nothing when nothing is running and nothing has ended', () => {
    render(<IntakeBar />);
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('⛔⛔ shows the file being read, how far as a real progress bar, and a Cancel key that lets it go', async () => {
    render(<IntakeBar />);
    act(() => useIntake.setState({ running: { name: 'Hook.wav', step: 'hearing', percent: 30 } }));
    const bar = screen.getByTestId('intake-progress');
    expect(bar.textContent).toContain('Finding the parts in Hook.wav…');
    const progress = screen.getByRole('progressbar');
    expect(progress.getAttribute('aria-valuenow')).toBe('30');
    expect(bar.textContent).toContain('30%');

    // ⛔ Wavelyne's own command key, never Handscore's kit.
    const cancel = screen.getByTestId('intake-cancel');
    expect(cancel.classList.contains('wavelyne-hard-button')).toBe(true);
    expect(cancel.textContent).toContain('Cancel');
    await act(() => {
      fireEvent.click(cancel);
      return Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('intake_cancel');
    expect(screen.queryByTestId('intake-progress')).toBeNull();
  });

  it('⛔ says what it found, line by line, until it is read', () => {
    render(<IntakeBar />);
    act(() =>
      useIntake.setState({
        answer: {
          said: {
            name: 'Hook',
            found: ['melody', 'bass'],
            notHeard: ['chords'],
            drumsLeftOut: true,
            vocalLeftAlone: false,
            truncatedFrom: null,
            readBpm: null,
            projectBpm: 120,
            matches: [],
            tracks: 2,
          },
        },
      }),
    );
    const result = screen.getByTestId('intake-result');
    expect(result.textContent).toContain('Melody and Bassline found.');
    expect(result.textContent).toContain('Not heard: Chords.');
    expect(result.textContent).toContain('The drums were left out.');
    fireEvent.click(screen.getByTestId('intake-dismiss'));
    expect(screen.queryByTestId('intake-result')).toBeNull();
  });

  it('⛔ says why a file did not come in, naming its format', () => {
    render(<IntakeBar />);
    act(() =>
      useIntake.setState({ answer: { refused: { why: 'codec', format: 'OGG', detail: '' } } }),
    );
    expect(screen.getByTestId('intake-refused').textContent).toContain(
      'That OGG file uses a codec Wavelyne can’t decode.',
    );
    fireEvent.click(screen.getByTestId('intake-dismiss'));
    expect(screen.queryByTestId('intake-refused')).toBeNull();
  });

  it('⚠ a let-go job is never a line', () => {
    render(<IntakeBar />);
    act(() =>
      useIntake.setState({ answer: { refused: { why: 'letGo', format: 'WAV', detail: '' } } }),
    );
    expect(screen.queryByRole('status')).toBeNull();
  });
});
