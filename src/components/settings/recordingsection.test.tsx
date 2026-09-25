/**
 * Settings → Recording — the count-in picker.
 *
 * ⛔ **SB9 — it was a bare `<select>`**, the platform's unstyled default beside
 * every styled picker in Settings. It is the product's `Selector` now, and the
 * two things the picker has to do are held here: the choice is stored, and it
 * is pushed to the engine on the same change.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

const { setCountIn } = vi.hoisted(() => ({
  setCountIn: vi.fn((_mode: string, _amount: number) => Promise.resolve()),
}));
vi.mock('../../state/transport', () => ({ setCountIn }));

const { resetPreferencesForTest, usePreferences } = await import('../../state/preferences');
const { RecordingSection } = await import('./RecordingSection');

beforeEach(() => {
  resetPreferencesForTest();
  setCountIn.mockClear();
});

describe('the count-in picker', () => {
  it('⛔ is the styled selector, under the id it always had', () => {
    render(<RecordingSection />);
    expect(screen.getByTestId('count-in')).toHaveClass('wavelyne-select');
  });

  it('stores the choice and hands the engine the same one', () => {
    render(<RecordingSection />);
    fireEvent.change(screen.getByTestId('count-in'), { target: { value: 'bars-2' } });

    expect(usePreferences.getState().countIn).toBe('bars-2');
    expect(setCountIn).toHaveBeenCalledWith('bars', 2);
  });
});
