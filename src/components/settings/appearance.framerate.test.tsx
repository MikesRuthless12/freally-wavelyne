/**
 * ⛔⛔ **SETTINGS ▸ APPEARANCE ▸ FRAME RATE** — TASK-679D (the owner, 2026-11-16, of his 240 Hz
 * screen: *"60 fps everywhere"*, with a setting to raise it). Sixty by default; *Display rate*
 * gives the page's one frame clock back to the display (`lib/frameClock.ts`), remembered
 * (`state/preferences.ts` › `frameRate`) and said on `<html>` for the titlebar's wordmark.
 */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import '../../i18n';

import { FRAMES_PER_SECOND, frameCap } from '../../lib/frameClock';
import { applyFrameRate } from '../../state/motion';
import { DEFAULTS, FRAME_RATES, usePreferences } from '../../state/preferences';
import { applySettings } from '../../state/settingsDraft';
import { AppearanceSection } from './AppearanceSection';

beforeEach(() => {
  usePreferences.setState({ frameRate: DEFAULTS.frameRate });
  applyFrameRate(DEFAULTS.frameRate);
});

afterEach(() => {
  usePreferences.setState({ frameRate: DEFAULTS.frameRate });
  applyFrameRate(DEFAULTS.frameRate);
});

describe('⛔ Settings ▸ Appearance ▸ Frame rate', () => {
  it('⛔ is sixty frames a second until somebody says otherwise', () => {
    expect(DEFAULTS.frameRate).toBe('sixty');
    expect(FRAME_RATES).toEqual(['sixty', 'display']);
    render(<AppearanceSection />);
    const control = screen.getByTestId('settings-frame-rate');
    expect(control).toHaveAccessibleName('Frame rate');
    expect(control).toHaveValue('sixty');
    expect(frameCap()).toBe(FRAMES_PER_SECOND);
  });

  it('⛔ Display rate takes the cap off the page’s frame clock, remembers it and says so on the page', async () => {
    render(<AppearanceSection />);
    const control = screen.getByTestId('settings-frame-rate');
    act(() => {
      fireEvent.change(control, { target: { value: 'display' } });
    });
    // ⛔ Shown on the page at once, remembered only by Apply (2026-11-17: Settings saves nothing
    // until Apply or OK).
    expect(frameCap()).toBeNull();
    expect(document.documentElement.dataset.frames).toBe('display');
    expect(control).toHaveValue('display');
    expect(usePreferences.getState().frameRate).toBe('sixty');
    await act(() => applySettings());
    expect(usePreferences.getState().frameRate).toBe('display');
    // ⚠ And back.
    act(() => {
      fireEvent.change(control, { target: { value: 'sixty' } });
    });
    await act(() => applySettings());
    expect(usePreferences.getState().frameRate).toBe('sixty');
    expect(frameCap()).toBe(FRAMES_PER_SECOND);
    expect(document.documentElement.dataset.frames).toBe('sixty');
  });

  it('says what each choice is, and what it costs', () => {
    render(<AppearanceSection />);
    const control = screen.getByTestId('settings-frame-rate');
    expect([...control.querySelectorAll('option')].map((option) => option.textContent)).toEqual([
      '60 fps',
      'Display rate',
    ]);
    expect(control).toHaveAccessibleDescription(/60 fps is lighter on fast screens/);
  });
});
