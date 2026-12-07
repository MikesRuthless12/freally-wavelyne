/**
 * ⛔⛔ **The interface sounds** — owner, 2026-10-06: Freally Flipcopy's sounds
 * for a dialog opening and closing and a panel shown and hidden, in Wavelyne,
 * with an On/Off in Settings. Flipcopy's `interfaceSounds.test.tsx`, ported:
 * every move asks the ENGINE for its sound as it starts (`ui_sound_play`, which
 * the mock records exactly as Rust would receive it — never `<audio>`), reduced
 * motion asks for the tick instead, the switch off asks for nothing, and
 * nothing sounds for what was already so when the window opened.
 */

import { StrictMode } from 'react';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';

import i18n from '../i18n';
import { Region } from '../components/layout/Region';
import { useModalSound } from '../components/motion/useModal';
import { Settings } from '../components/settings/Settings';
import { PanelButtons } from '../components/titlebar/PanelButtons';
import { showPanel, togglePanel, useSettingsOpen } from '../state/layout';
import { attachPanel, detachPanel, resetPanelsForTest, usePanels } from '../state/panels';
import {
  DEFAULTS,
  flushPreferences,
  resetPreferencesForTest,
  usePreferences,
} from '../state/preferences';

import { resetInterfaceSoundsForTest } from './interfaceSounds';
import { useShortcuts } from './useShortcuts';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('./backend', () => ({ callBackend, hasBackend }));

/** Every sound asked of the engine so far, in order. */
const sounds = (): unknown[] =>
  callBackend.mock.calls
    .filter(([command]) => command === 'ui_sound_play')
    .map(([, args]) => args?.sound);

/** The shortcut dispatcher, as `App` mounts it. */
function Keys() {
  useShortcuts(true);
  return null;
}

/** The titlebar's row, Settings, and the dispatcher: what a producer presses. */
function Chrome() {
  return (
    <>
      <Keys />
      <PanelButtons />
      <Settings />
    </>
  );
}

/** The producer touches the window — a key nothing is bound to. */
const touch = () => fireEvent.keyDown(window, { key: 'Shift' });

/**
 * Makes `prefers-reduced-motion: reduce` match, or not — at this test's own
 * call site, as `src/test/setup.ts` asks.
 */
function reduceMotion(reduce: boolean): void {
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    value: vi.fn((query: string) => ({
      matches: reduce && query.includes('prefers-reduced-motion'),
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    })),
  });
}

beforeEach(async () => {
  resetPreferencesForTest();
  usePreferences.setState({ loaded: true });
  resetPanelsForTest();
  resetInterfaceSoundsForTest();
  useSettingsOpen.setState({ open: false, section: 'general' });
  callBackend.mockClear();
  hasBackend.mockReturnValue(true);
  reduceMotion(false);
  await i18n.changeLanguage('en');
});

afterEach(() => {
  reduceMotion(false);
});

describe('the interface sounds', () => {
  it('Settings opens and closes with the dialog’s sounds', async () => {
    render(<Chrome />);
    fireEvent.click(screen.getByTestId('panel-button-settings'));
    const dialog = await screen.findByTestId('settings');
    fireEvent.keyDown(dialog, { key: 'Escape' });
    await waitFor(() => {
      expect(sounds()).toEqual(['modal.open', 'modal.close']);
    });
  });

  it('a panel hides and shows with the panel’s sounds — from its button and its chord', async () => {
    // ⚠ The rack: docked at the first run (TASK-398B), over the arrangement.
    render(<Chrome />);
    fireEvent.click(screen.getByTestId('panel-button-patterns'));
    expect(usePreferences.getState().panels.patterns).toBe(false);
    fireEvent.click(screen.getByTestId('panel-button-patterns'));
    // ⚠ `Mod+2` is the rack's chord; outside macOS `Mod` is Ctrl, and a digit
    // is matched by its `code` (AZERTY's `2` key is `é`).
    fireEvent.keyDown(window, { key: '2', code: 'Digit2', ctrlKey: true });
    fireEvent.keyDown(window, { key: '2', code: 'Digit2', ctrlKey: true });
    await waitFor(() => {
      expect(sounds()).toEqual(['panel.hide', 'panel.show', 'panel.hide', 'panel.show']);
    });
  });

  it('⛔ a panel in its own window opens and hides with the same two sounds (TASK-398B)', () => {
    // ⚠ Nothing popped anywhere: its window showing is a panel shown.
    render(<Chrome />);
    fireEvent.click(screen.getByTestId('panel-button-mixer'));
    expect(callBackend).toHaveBeenCalledWith('panel_detach', { region: 'mixer' });
    act(() => {
      usePanels.setState((state) => ({ away: { ...state.away, mixer: true } }));
    });
    fireEvent.click(screen.getByTestId('panel-button-mixer'));
    expect(callBackend).toHaveBeenCalledWith('panel_attach', { region: 'mixer' });
    expect(sounds()).toEqual(['panel.show', 'panel.hide']);
  });

  it('a panel pops out and back in with its own sounds; raising one already out is silent', () => {
    render(
      <Region glyph="mixer" title="Mixer" hint="" testId="region" detach="mixer">
        <span />
      </Region>,
    );
    fireEvent.click(screen.getByTestId('detach-mixer'));
    expect(callBackend).toHaveBeenCalledWith('panel_detach', { region: 'mixer' });
    act(() => {
      usePanels.setState((state) => ({ away: { ...state.away, mixer: true } }));
    });
    // ⚠ Asking for the mixer while its window is out RAISES the window.
    showPanel('mixer');
    void detachPanel('mixer');
    void attachPanel('mixer');
    expect(sounds()).toEqual(['panel.popOut', 'panel.popIn']);
  });

  it('reduced motion has no move, so the tick plays instead', async () => {
    reduceMotion(true);
    render(<Chrome />);
    fireEvent.click(screen.getByTestId('panel-button-settings'));
    fireEvent.keyDown(await screen.findByTestId('settings'), { key: 'Escape' });
    fireEvent.click(screen.getByTestId('panel-button-mixer'));
    void detachPanel('room');
    await waitFor(() => {
      expect(sounds()).toEqual(['still', 'still', 'still', 'still']);
    });
  });

  it('⛔ switched off in Settings, the page asks for none — and the setting is stored for the engine', async () => {
    render(<Chrome />);
    fireEvent.click(screen.getByTestId('panel-button-settings'));
    // ⚠ General, since 2026-10-10: the switches for the whole application.
    fireEvent.click(await screen.findByTestId('settings-tab-general'));
    const toggle = await screen.findByTestId('settings-sounds-interface');
    expect(toggle).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-checked', 'false');
    // ⛔ Written by Apply (the owner, 2026-11-17: Settings saves nothing until Apply or OK).
    fireEvent.click(screen.getByTestId('settings-apply'));
    await waitFor(() => {
      expect(usePreferences.getState().interfaceSounds).toBe(false);
    });

    // ⛔ The engine reads the same key out of the stored document.
    flushPreferences();
    const written = callBackend.mock.calls
      .filter(([command]) => command === 'preferences_write')
      .map(([, args]) => JSON.parse(String(args?.document)) as Record<string, unknown>);
    expect(written.at(-1)).toMatchObject({ interfaceSounds: false });

    const from = sounds().length;
    fireEvent.keyDown(screen.getByTestId('settings'), { key: 'Escape' });
    await waitFor(() => {
      expect(screen.queryByTestId('settings')).toBeNull();
    });
    fireEvent.click(screen.getByTestId('panel-button-mixer'));
    void detachPanel('room');
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(sounds().slice(from)).toEqual([]);

    // and back on
    fireEvent.click(screen.getByTestId('panel-button-settings'));
    fireEvent.click(await screen.findByTestId('settings-sounds-interface'));
    fireEvent.click(screen.getByTestId('settings-ok'));
    await waitFor(() => {
      expect(usePreferences.getState().interfaceSounds).toBe(true);
    });
    fireEvent.click(screen.getByTestId('panel-button-mixer'));
    // ⚠ OK closes Settings, and with the sounds back on, its close is heard.
    expect(sounds().slice(from)).toEqual(['modal.close', 'panel.show']);
  });

  it('nothing plays for what was already so when the window opened', () => {
    // A layout restored at startup: the mixer hidden, Settings already open.
    usePreferences.setState({ panels: { ...DEFAULTS.panels, mixer: false } });
    useSettingsOpen.setState({ open: true });
    render(<Chrome />);
    expect(screen.getByTestId('settings')).toBeInTheDocument();
    expect(screen.getByTestId('panel-button-mixer')).toHaveAttribute('aria-pressed', 'false');
    expect(sounds()).toEqual([]);
  });

  it('⛔ and nothing plays until the producer has done something in this window', async () => {
    render(<Chrome />);
    // A recovery offer, an update prompt, another window's preference — a
    // change nobody's hand made, arriving while the window is still opening.
    act(() => {
      useSettingsOpen.setState({ open: true });
    });
    togglePanel('mixer');
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(sounds()).toEqual([]);

    touch();
    togglePanel('mixer');
    act(() => {
      useSettingsOpen.setState({ open: false });
    });
    await waitFor(() => {
      expect(sounds()).toEqual(['panel.show', 'modal.close']);
    });
  });

  it('a dialog mounted on a press opens and closes with its sounds, even under StrictMode', async () => {
    function Mounted({ opensOnMount }: { opensOnMount: boolean }) {
      useModalSound(true, opensOnMount);
      return null;
    }
    touch();
    // ⚠ React's development double effects must not make a sound of their own.
    const review = render(
      <StrictMode>
        <Mounted opensOnMount />
      </StrictMode>,
    );
    await Promise.resolve();
    expect(sounds()).toEqual(['modal.open']);
    review.unmount();
    await waitFor(() => {
      expect(sounds()).toEqual(['modal.open', 'modal.close']);
    });

    // ⚠ One already open when the window opened (the first-run agreement)
    // opens silently, and closes with a sound once it is answered.
    const gate = render(<Mounted opensOnMount={false} />);
    await Promise.resolve();
    expect(sounds()).toEqual(['modal.open', 'modal.close']);
    gate.unmount();
    await waitFor(() => {
      expect(sounds()).toEqual(['modal.open', 'modal.close', 'modal.close']);
    });
  });
});
