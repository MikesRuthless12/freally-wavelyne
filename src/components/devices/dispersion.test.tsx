/**
 * ⛔⛔ **WAVELYNE DISPERSION DELAY'S FACE** — TASK-462: the dispersion curve, drawn from the
 * device's own design (`dispersion_curve`, the same stages the audio runs), its two sides apart
 * when the stereo offset parts them, the longest delay and the stage count in a display strip, and
 * the curve asked for again whenever a control moves.
 */
import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { callBackend } from '../../lib/backend';
import { DispersionFace } from './DispersionFace';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const CURVE = {
  hz: [20, 100, 1_000, 10_000],
  leftMs: [0, 80.5, 30, 0],
  rightMs: [0, 60, 40, 2],
  peakMs: 80.5,
};

beforeEach(() => {
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve((command === 'dispersion_curve' ? CURVE : undefined) as never),
  );
});

afterEach(() => {
  vi.clearAllMocks();
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 4; turn += 1) await Promise.resolve();
  });
}

describe('Wavelyne Dispersion Delay’s face', () => {
  it('⛔ draws each side’s delay by frequency, named, with the longest and the stage count', async () => {
    render(<DispersionFace track="t1" device="d1" stages={512} revision="a" />);
    await settle();
    expect(callBackend).toHaveBeenCalledWith('dispersion_curve', { track: 't1', device: 'd1' });
    const picture = screen.getByRole('img', { name: /delay/i });
    const curves = picture.querySelectorAll('path[data-side]');
    expect(curves).toHaveLength(2);
    for (const curve of curves) expect(curve.getAttribute('d')?.length ?? 0).toBeGreaterThan(10);
    expect(screen.getByTestId('dispersion-peak').textContent).toBe('80.5 ms');
    expect(screen.getByTestId('dispersion-stages').textContent).toBe('512');
  });

  it('⛔ asks for the curve again when a control moves, and not otherwise', async () => {
    const { rerender } = render(<DispersionFace track="t1" device="d1" stages={64} revision="a" />);
    await settle();
    rerender(<DispersionFace track="t1" device="d1" stages={64} revision="a" />);
    await settle();
    const asked = () =>
      vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'dispersion_curve')
        .length;
    expect(asked()).toBe(1);
    rerender(<DispersionFace track="t1" device="d1" stages={128} revision="b" />);
    await settle();
    expect(asked()).toBe(2);
  });
});
