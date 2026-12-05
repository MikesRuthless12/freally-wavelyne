/**
 * ⛔⛔ **EVERY SETTINGS PANEL STAGES, NOTHING IS WRITTEN BEFORE APPLY** — the owner, 2026-11-17:
 * *"so it doesn't apply any settings unless you actually mean to change them"*. For each panel: a
 * change shows on the panel, writes nothing, marks the panel; Apply writes it; Cancel throws it
 * away (and puts back a look previewed on the page); Restore Defaults stages the panel's defaults.
 */
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../../i18n';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({ value: undefined, error: undefined }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  hasBackend: vi.fn(() => true),
  callBackendResult,
}));

const { Settings } = await import('./Settings');
const { useSettingsOpen } = await import('../../state/layout');
const { useSettingsDraft } = await import('../../state/settingsDraft');
const { useMidi } = await import('../../state/midi');
const { usePlugins } = await import('../../state/plugins');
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
  callBackendResult.mockClear();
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
    const before = usePreferences.getState().interfaceSounds;
    fireEvent.click(screen.getByTestId('settings-sounds-interface'));
    expect(usePreferences.getState().interfaceSounds).toBe(before);
    expect(screen.getByTestId('settings-tab-general-mark')).toBeInTheDocument();
    await apply();
    expect(usePreferences.getState().interfaceSounds).toBe(!before);
  });

  it('⛔ has no Skip the splash screen: the intro plays on the first run only (TASK-1342)', () => {
    openAt('general');
    expect(screen.queryByTestId('settings-skip-splash')).toBeNull();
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

describe('⛔ Accessibility (TASK-1343)', () => {
  it('⛔ a palette, the contrast and the text size are previewed, written by Apply, put back by Cancel', () => {
    openAt('accessibility');
    choose('settings-color-vision', 'red-green');
    choose('settings-contrast', 'high');
    choose('settings-text-size', '1.5');
    // ⚠ Shown at once: a palette or a size is judged by looking at it.
    const html = document.documentElement;
    expect(html.dataset.colorVision).toBe('red-green');
    expect(html.dataset.contrast).toBe('high');
    expect(html.style.zoom).toBe('1.5');
    expect(usePreferences.getState().accessibility).toEqual(DEFAULTS.accessibility);
    expect(screen.getByTestId('settings-tab-accessibility-mark')).toBeInTheDocument();
    fireEvent.click(screen.getByTestId('settings-cancel'));
    expect(html.dataset.colorVision).toBeUndefined();
    expect(html.dataset.contrast).toBe('normal');
    expect(html.style.zoom).toBe('');
    expect(usePreferences.getState().accessibility).toEqual(DEFAULTS.accessibility);
  });

  it('Apply writes them', async () => {
    openAt('accessibility');
    choose('settings-color-vision', 'mono');
    choose('settings-text-size', '2');
    await apply();
    expect(usePreferences.getState().accessibility).toEqual({
      ...DEFAULTS.accessibility,
      colorVision: 'mono',
      textScale: 2,
    });
  });

  it("⛔ Reduce motion here is the same choice as Appearance's", async () => {
    openAt('accessibility');
    choose('settings-accessibility-reduce', 'reduce');
    expect(document.documentElement.dataset.motion).toBe('reduce');
    expect(document.documentElement.dataset.reduceMotion).toBe('true');
    await apply();
    expect(usePreferences.getState().motion.reduce).toBe('reduce');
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

describe('⛔ Audio', () => {
  const DEVICES = {
    outputs: [{ name: 'Interface', sampleRates: [48000], minPeriodFrames: 128 }],
    inputs: [],
    failures: [],
    running: null,
    settings: { device: null, mode: 'lowLatencyShared' },
    grantedPeriodFrames: null,
    granted: null,
    sampleRate: 48000,
  };

  it('⛔ a device chosen is not opened before Apply', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve((command === 'audio_devices' ? DEVICES : undefined) as unknown),
    );
    openAt('audio');
    await screen.findByTestId('audio-device');
    choose('audio-device', 'Interface');
    expect(screen.getByTestId('audio-device')).toHaveValue('Interface');
    expect(callBackend.mock.calls.some(([command]) => command === 'audio_set_device')).toBe(false);
    await apply();
    expect(callBackend).toHaveBeenCalledWith('audio_set_device', {
      device: 'Interface',
      mode: 'lowLatencyShared',
    });
  });

  it('Cancel opens nothing', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve((command === 'audio_devices' ? DEVICES : undefined) as unknown),
    );
    openAt('audio');
    await screen.findByTestId('audio-device');
    choose('audio-mode', 'exclusive');
    fireEvent.click(screen.getByTestId('settings-cancel'));
    expect(callBackend.mock.calls.some(([command]) => command === 'audio_set_device')).toBe(false);
  });
});

describe('⛔ MIDI', () => {
  const sent = (command: string) => callBackend.mock.calls.some(([each]) => each === command);

  beforeEach(() => {
    useMidi.setState({ ports: [{ name: 'Keys' }], status: null, busy: false });
  });

  it('⛔ a keyboard chosen is not opened before Apply', async () => {
    openAt('midi');
    fireEvent.click(screen.getByTestId('midi-port-0'));
    expect(screen.getByTestId('midi-port-0')).toBeChecked();
    expect(sent('midi_input_select')).toBe(false);
    await apply();
    expect(callBackend).toHaveBeenCalledWith('midi_input_select', { name: 'Keys' });
  });

  it('⛔ how the keyboard plays is sent by Apply, never on a change', async () => {
    openAt('midi');
    fireEvent.click(screen.getByTestId('midi-chords'));
    expect(screen.getByTestId('midi-chords')).toHaveAttribute('aria-checked', 'true');
    expect(sent('midi_input_play_as')).toBe(false);
    await apply();
    expect(sent('midi_input_play_as')).toBe(true);
  });

  it('Cancel sends nothing', () => {
    openAt('midi');
    fireEvent.click(screen.getByTestId('midi-port-0'));
    fireEvent.click(screen.getByTestId('midi-chords'));
    fireEvent.click(screen.getByTestId('settings-cancel'));
    expect(sent('midi_input_select')).toBe(false);
    expect(sent('midi_input_play_as')).toBe(false);
  });
});

describe('⛔ Plugins', () => {
  const STANDARD = 'C:/Program Files/Common Files/VST3';
  const MINE = 'D:/Plugins';
  const sent = (command: string) => callBackend.mock.calls.some(([each]) => each === command);

  beforeEach(() => {
    usePlugins.setState({
      loaded: true,
      problem: undefined,
      state: {
        folders: [
          { path: STANDARD, format: 'vst3', source: 'standard', enabled: true, missing: false },
          { path: MINE, format: null, source: 'user', enabled: true, missing: false },
        ],
        foldersRemaining: 4,
        index: { plugins: [], blocked: [] },
        scanning: null,
      },
    });
  });

  it('⛔ a standard folder switched off waits for Apply', async () => {
    openAt('plugins');
    const walk = screen.getByTestId(`plugin-path-${STANDARD}`).querySelector('input');
    fireEvent.click(walk as HTMLElement);
    expect(walk).not.toBeChecked();
    expect(sent('plugins_set_folder_enabled')).toBe(false);
    await apply();
    expect(callBackend).toHaveBeenCalledWith('plugins_set_folder_enabled', {
      path: STANDARD,
      enabled: false,
    });
  });

  it('⛔ a folder removed leaves the list, and is removed by Apply', async () => {
    openAt('plugins');
    fireEvent.click(screen.getByTestId(`plugin-path-remove-${MINE}`));
    expect(screen.queryByTestId(`plugin-path-${MINE}`)).toBeNull();
    expect(sent('plugins_remove_folder')).toBe(false);
    await apply();
    expect(callBackend).toHaveBeenCalledWith('plugins_remove_folder', { path: MINE });
  });

  it('⛔ a folder picked is listed, and added only by Apply, by the picker’s token', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve((command === 'plugins_pick_folder' ? [3, 'E:/More'] : undefined) as unknown),
    );
    openAt('plugins');
    fireEvent.click(screen.getByTestId('plugin-path-add'));
    expect(await screen.findByTestId('plugin-path-E:/More')).toBeInTheDocument();
    expect(callBackendResult).not.toHaveBeenCalledWith('plugins_add_picked', { token: 3 });
    await apply();
    expect(callBackendResult).toHaveBeenCalledWith('plugins_add_picked', { token: 3 });
  });

  it('Cancel adds, removes and switches nothing', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve((command === 'plugins_pick_folder' ? [4, 'F:/Other'] : undefined) as unknown),
    );
    openAt('plugins');
    fireEvent.click(screen.getByTestId('plugin-path-add'));
    await screen.findByTestId('plugin-path-F:/Other');
    fireEvent.click(screen.getByTestId(`plugin-path-remove-${MINE}`));
    fireEvent.click(screen.getByTestId('settings-cancel'));
    expect(callBackendResult).not.toHaveBeenCalled();
    for (const command of ['plugins_remove_folder', 'plugins_set_folder_enabled']) {
      expect(sent(command), command).toBe(false);
    }
  });
});

describe('⛔ Shortcuts', () => {
  it('⛔ a key captured is staged, shown, and bound only by Apply', async () => {
    openAt('shortcuts');
    const key = screen.getByTestId('shortcut-panel.explorer');
    fireEvent.click(key);
    fireEvent.keyDown(key, { key: 'F9', code: 'F9' });
    expect(key.textContent).toContain('F9');
    expect(usePreferences.getState().shortcuts['panel.explorer']).toBeUndefined();
    await apply();
    expect(usePreferences.getState().shortcuts['panel.explorer']).toBe('F9');
  });

  it('Cancel binds nothing', () => {
    openAt('shortcuts');
    const key = screen.getByTestId('shortcut-panel.explorer');
    fireEvent.click(key);
    fireEvent.keyDown(key, { key: 'F9', code: 'F9' });
    fireEvent.click(screen.getByTestId('settings-cancel'));
    expect(usePreferences.getState().shortcuts['panel.explorer']).toBeUndefined();
  });
});
