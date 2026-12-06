/**
 * ⛔ TASK-1340.8: Wavelyne Tune's face — the note sung, its cents in words, the note it is pulled
 * to, and nothing made up when nothing is sung.
 */

import { render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type { TuneView } from '../../bindings/TuneView';

let answer: TuneView | null = null;
vi.mock('./m12faces/live', () => ({
  usePolled: vi.fn(() => answer),
}));

import { TuneFace } from './TuneFace';

beforeEach(() => {
  answer = null;
});

describe('⛔ TASK-1340.8: Wavelyne Tune’s face', () => {
  it('a voice 40 cents flat of A4 is drawn as its note, its cents in words and the mark', () => {
    answer = { voiced: true, sung: 68.6, out: 69, target: 69 };
    render(<TuneFace device="device-1" />);
    expect(screen.getByTestId('tune-sung').textContent).toBe('Sung: A4');
    expect(screen.getByTestId('tune-target').textContent).toBe('Pulled to A4');
    expect(screen.getByTestId('tune-said').textContent).toBe('40 cents flat of A4');
    // ⛔ The picture says the same words as its label, and its mark sits left of the middle.
    expect(screen.getByTestId('tune-bar').getAttribute('aria-label')).toBe('40 cents flat of A4');
    expect(screen.getByTestId('tune-bar').getAttribute('data-cents')).toBe('-40');
    expect(Number(screen.getByTestId('tune-mark').getAttribute('x'))).toBeLessThan(100);
  });

  it('sharp is a word too, never colour alone', () => {
    answer = { voiced: true, sung: 60.12, out: 60, target: 60 };
    render(<TuneFace device="device-1" />);
    expect(screen.getByTestId('tune-said').textContent).toBe('12 cents sharp of C4');
  });

  it('nothing sung is said, and nothing is drawn on the bar', () => {
    answer = { voiced: false, sung: null, out: null, target: null };
    render(<TuneFace device="device-1" />);
    expect(screen.getByTestId('tune-sung').textContent).toBe('Nothing sung');
    expect(screen.getByTestId('tune-target').textContent).toBe('No note to pull to');
    expect(screen.queryByTestId('tune-mark')).toBeNull();
  });

  it('before the first answer it says nothing sung', () => {
    render(<TuneFace device="device-1" />);
    expect(screen.getByTestId('tune-said').textContent).toBe('Nothing sung');
  });
});
