/**
 * ⛔⛔ **EVERY SETTINGS PANEL STAGES, NOTHING IS WRITTEN BEFORE APPLY** — the owner, 2026-11-17:
 * *"so it doesn't apply any settings unless you actually mean to change them"*. For each panel: a
 * change shows on the panel, writes nothing, marks the panel; Apply writes it; Cancel throws it
 * away (and puts back a look previewed on the page); Restore Defaults stages the panel's defaults.
 */
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../../i18n';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  hasBackend: vi.fn(() => true),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

const { Settings } = await import('./Settings');
const { useSettingsOpen } = await import('../../state/layout');
const { useSettingsDraft } = await import('../../state/settingsDraft');
const { DEFAULTS, resetPreferencesForTest, usePreferences } =
  await import('../../state/preferences');

type Section = Parameters<ReturnType<typeof useSettingsOpen.getState>['setSection']>[0];

function openAt(section: Section) {
  act(() => {
    useSettingsOpen.setState({ open: true, section });
  });
  render(<Settings />);
}

const apply = async () => {
  fireEvent.click(screen.getByTestId('settings-apply'));
  await waitFor(() => {
    expect(screen.getByTestId('settings-apply')).toBeDisabled();
  });
};

/** Picks `value` in the native picker `testId` (a `Selector`), as a producer does. */
function choose(testId: string, value: string) {
  fireEvent.change(screen.getByTestId(testId), { target: { value } });
}

beforeEach(() => {
  resetPreferencesForTest();
  useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined));
  delete document.documentElement.dataset.motion;
});

afterEach(() => {
  act(() => {
    useSettingsOpen.setState({ open: false });
  });
});

describe('⛔ General', () => {
  it('a toggle is staged, its panel marked, and Apply writes it', async () => {
    openAt('general');
    const before = usePreferences.getState().skipSplash;
    fireEvent.click(screen.getByTestId('settings-skip-splash'));
    expect(usePreferences.getState().skipSplash).toBe(before);
    expect(screen.getByTestId('settings-tab-general-mark')).toBeInTheDocument();
    await apply();
    expect(usePreferences.getState().skipSplash).toBe(!before);
  });

  it('Restore Defaults stages the defaults; Cancel writes nothing', () => {
    act(() => {
      usePreferences.getState().update({ interfaceSounds: !DEFAULTS.interfaceSounds });
    });
    openAt('general');
    fireEvent.click(screen.getByTestId('settings-restore'));
    expect(screen.getByTestId('settings-apply')).toBeEnabled();
    fireEvent.click(screen.getByTestId('settings-cancel'));
    expect(usePreferences.getState().interfaceSounds).toBe(!DEFAULTS.interfaceSounds);
  });
});

describe('⛔ Appearance', () => {
  it('⛔ motion is previewed on the page, written by Apply, and put back by Cancel', () => {
    openAt('appearance');
    choose('settings-reduce', 'reduce');
    // ⚠ Shown at once: a look is judged by looking at it.
    expect(document.documentElement.dataset.motion).toBe('reduce');
    expect(usePreferences.getState().motion.reduce).toBe(DEFAULTS.motion.reduce);
    fireEvent.click(screen.getByTestId('settings-cancel'));
    expect(document.documentElement.dataset.motion).toBeUndefined();
    expect(usePreferences.getState().motion.reduce).toBe(DEFAULTS.motion.reduce);
  });

  it('the theme is staged and written by Apply', async () => {
    openAt('appearance');
    const other = usePreferences.getState().theme === 'light' ? 'dark' : 'light';
    choose('settings-theme', other);
    expect(usePreferences.getState().theme).not.toBe(other);
    await apply();
    expect(usePreferences.getState().theme).toBe(other);
  });

  it('the performance meter is staged and written by Apply', async () => {
    openAt('appearance');
    const shown = usePreferences.getState().perfMeter.show;
    fireEvent.click(screen.getByTestId('settings-perf-meter'));
    expect(usePreferences.getState().perfMeter.show).toBe(shown);
    await apply();
    expect(usePreferences.getState().perfMeter.show).toBe(!shown);
  });
});

describe('⛔ Language', () => {
  afterEach(async () => {
    await act(() => i18n.changeLanguage('en'));
  });

  it('⛔ is shown at once, remembered by Apply, and put back by Cancel', async () => {
    openAt('language');
    choose('settings-language', 'de');
    await waitFor(() => {
      expect(i18n.language).toBe('de');
    });
    expect(usePreferences.getState().locale).toBe(DEFAULTS.locale);
    fireEvent.click(screen.getByTestId('settings-cancel'));
    await waitFor(() => {
      expect(i18n.language).toBe('en');
    });
    expect(usePreferences.getState().locale).toBe(DEFAULTS.locale);
  });

  it('Apply remembers it', async () => {
    openAt('language');
    choose('settings-language', 'fr');
    await apply();
    expect(usePreferences.getState().locale).toBe('fr');
  });
});

describe('⛔ Export, Recording, Updates, Collaboration', () => {
  it('Export: a choice is staged and written by Apply', async () => {
    openAt('export');
    const before = usePreferences.getState().export.normalise;
    fireEvent.click(screen.getByTestId('export-normalise'));
    expect(usePreferences.getState().export.normalise).toBe(before);
    await apply();
    expect(usePreferences.getState().export.normalise).toBe(!before);
  });

  it('⛔ Recording: the count-in reaches neither the document nor the engine before Apply', async () => {
    openAt('recording');
    const before = usePreferences.getState().countIn;
    const other = before === 'off' ? 'bars-1' : 'off';
    choose('count-in', other);
    expect(usePreferences.getState().countIn).toBe(before);
    expect(callBackend.mock.calls.some(([command]) => command.includes('count_in'))).toBe(false);
    await apply();
    expect(usePreferences.getState().countIn).toBe(other);
    expect(callBackend.mock.calls.some(([command]) => command.includes('count_in'))).toBe(true);
  });

  it('Updates: checking at launch is staged and written by Apply', async () => {
    openAt('updates');
    const before = usePreferences.getState().updateCheckAtLaunch;
    fireEvent.click(screen.getByTestId('updates-at-launch'));
    expect(usePreferences.getState().updateCheckAtLaunch).toBe(before);
    await apply();
    expect(usePreferences.getState().updateCheckAtLaunch).toBe(!before);
  });

  it('Collaboration: the STUN list is staged and written by Apply', async () => {
    openAt('collaboration');
    fireEvent.change(screen.getByTestId('stun-servers'), {
      target: { value: 'stun:stun.example.org:3478' },
    });
    expect(usePreferences.getState().collaboration.stun).toEqual(DEFAULTS.collaboration.stun);
    await apply();
    expect(usePreferences.getState().collaboration.stun).toEqual(['stun:stun.example.org:3478']);
  });
});
