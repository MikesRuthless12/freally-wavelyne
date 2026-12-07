/**
 * ⛔⛔ **SETTINGS ▸ APPEARANCE HIDES THE PERFORMANCE METER, OR PICKS ITS
 * FIGURES** — TASK-638: *"Settings can hide it or pick which of the three
 * show"*. The switches write the one preference the titlebar reads
 * (`state/preferences.ts` › `perfMeter`), and the bar follows.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { resetPerfForTest } from '../../state/perf';
import { DEFAULTS, resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { applySettings } from '../../state/settingsDraft';

import { PerfMeter } from '../titlebar/PerfMeter';
import { AppearanceSection } from './AppearanceSection';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  hasBackend: () => false,
}));

beforeEach(() => {
  resetPreferencesForTest();
  resetPerfForTest();
});

describe('the performance meter in Settings ▸ Appearance', () => {
  it('⛔ shows the meter and its three figures, each a named switch with its line', () => {
    render(<AppearanceSection />);
    const meter = screen.getByTestId('settings-perf-meter');
    expect(meter).toHaveAttribute('role', 'switch');
    expect(meter).toHaveAttribute('aria-checked', 'true');
    expect(meter).toHaveAccessibleName('Performance meter');
    for (const [figure, name] of [
      ['audio', 'Audio figure'],
      ['cpu', 'CPU figure'],
      ['ram', 'Memory figure'],
    ] as const) {
      const one = screen.getByTestId(`settings-perf-${figure}`);
      expect(one, figure).toHaveAccessibleName(name);
      expect(one, figure).toHaveAttribute('aria-checked', 'true');
      expect(one, figure).toBeEnabled();
    }
  });

  // ⚠ Each switch is staged and written by Apply (2026-11-17: Settings saves nothing until Apply).
  it('⛔⛔ hides the meter on the bar, and the figure switches wait, disabled, until it is back', async () => {
    render(
      <>
        <AppearanceSection />
        <PerfMeter />
      </>,
    );
    expect(screen.getByTestId('perf-meter')).toBeInTheDocument();
    act(() => {
      fireEvent.click(screen.getByTestId('settings-perf-meter'));
    });
    await act(() => applySettings());
    expect(usePreferences.getState().perfMeter.show).toBe(false);
    expect(screen.queryByTestId('perf-meter')).toBeNull();
    expect(screen.getByTestId('settings-perf-cpu')).toBeDisabled();
    act(() => {
      fireEvent.click(screen.getByTestId('settings-perf-meter'));
    });
    await act(() => applySettings());
    expect(screen.getByTestId('perf-meter')).toBeInTheDocument();
    expect(screen.getByTestId('settings-perf-cpu')).toBeEnabled();
  });

  it('⛔ picks which of the three show, and keeps the others as they were', async () => {
    render(
      <>
        <AppearanceSection />
        <PerfMeter />
      </>,
    );
    act(() => {
      fireEvent.click(screen.getByTestId('settings-perf-cpu'));
    });
    await act(() => applySettings());
    expect(usePreferences.getState().perfMeter).toEqual({
      ...DEFAULTS.perfMeter,
      figures: { audio: true, cpu: false, ram: true },
    });
    expect(screen.queryByTestId('perf-cpu')).toBeNull();
    expect(screen.getByTestId('perf-audio')).toBeInTheDocument();
    expect(screen.getByTestId('perf-ram')).toBeInTheDocument();
    act(() => {
      fireEvent.click(screen.getByTestId('settings-perf-ram'));
    });
    await act(() => applySettings());
    expect(screen.queryByTestId('perf-ram')).toBeNull();
    expect(usePreferences.getState().perfMeter.figures).toEqual({
      audio: true,
      cpu: false,
      ram: false,
    });
  });
});
