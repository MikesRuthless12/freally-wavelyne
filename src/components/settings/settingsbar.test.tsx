/**
 * ⛔⛔ **THE SETTINGS BAR: RESTORE DEFAULTS, OK, CANCEL, APPLY** — the owner, 2026-11-17: *"there
 * should be an "OK", "Apply" and "Cancel" button for the settings just like Sourcerer, so it
 * doesn't apply any settings unless you actually mean to change them"*; *"all my apps should have
 * the "Restore Defaults" and "OK", "Apply" and "Cancel" buttons for their settings"*.
 *
 * ▶ Freally Sourcerer's bar (`SettingsButtonBar.svelte`): Restore Defaults at the start, OK,
 * Cancel and Apply at the end. Apply is lit only while something is staged and leaves the dialog
 * open; OK applies and closes; Cancel throws the draft away and closes. ⛔ Every other way out
 * (the close button, Escape, a press on the ground) is Cancel: Sourcerer's Escape only cleared its
 * marks and left what was previewed on the page. A panel with a staged change wears a dot.
 */
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  hasBackend: vi.fn(() => true),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

const { Settings } = await import('./Settings');
const { useSettingsOpen } = await import('../../state/layout');
const { stageSetting, useSettingsDraft } = await import('../../state/settingsDraft');

function opened(section: 'general' | 'export' | 'about' = 'export') {
  act(() => {
    useSettingsOpen.setState({ open: true, section });
  });
  render(<Settings />);
}

/** Stages a change on the Export panel, as the panel would: a write, a preview and its undo. */
function staged() {
  const commit = vi.fn();
  const revert = vi.fn();
  act(() => {
    stageSetting('export', 'export.test', 'wav', { commit, preview: vi.fn(), revert });
  });
  return { commit, revert };
}

beforeEach(() => {
  useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
});

afterEach(() => {
  act(() => {
    useSettingsOpen.setState({ open: false });
  });
});

describe('⛔ the Settings bar', () => {
  it('draws Restore Defaults at the start and OK, Cancel, Apply at the end, each named', () => {
    opened();
    const bar = screen.getByTestId('settings-bar');
    const named = [...bar.querySelectorAll('button')].map((button) => button.textContent);
    expect(named).toEqual(['Restore Defaults', 'OK', 'Cancel', 'Apply']);
  });

  it('⛔ lights Apply only while something is staged', () => {
    opened();
    expect(screen.getByTestId('settings-apply')).toBeDisabled();
    staged();
    expect(screen.getByTestId('settings-apply')).toBeEnabled();
  });

  it('⛔ Apply writes the change and stays open; the panel’s dot goes', async () => {
    opened();
    const { commit } = staged();
    expect(screen.getByTestId('settings-tab-export-mark')).toBeInTheDocument();
    fireEvent.click(screen.getByTestId('settings-apply'));
    await waitFor(() => {
      expect(commit).toHaveBeenCalledTimes(1);
    });
    expect(useSettingsOpen.getState().open).toBe(true);
    expect(screen.queryByTestId('settings-tab-export-mark')).toBeNull();
    expect(screen.getByTestId('settings-apply')).toBeDisabled();
  });

  it('⛔ OK writes the change and closes', async () => {
    opened();
    const { commit } = staged();
    fireEvent.click(screen.getByTestId('settings-ok'));
    await waitFor(() => {
      expect(useSettingsOpen.getState().open).toBe(false);
    });
    expect(commit).toHaveBeenCalledTimes(1);
  });

  it('⛔ Cancel writes nothing, puts the preview back, and closes', () => {
    opened();
    const { commit, revert } = staged();
    fireEvent.click(screen.getByTestId('settings-cancel'));
    expect(commit).not.toHaveBeenCalled();
    expect(revert).toHaveBeenCalledTimes(1);
    expect(useSettingsOpen.getState().open).toBe(false);
  });

  it.each([
    ['the close button', () => fireEvent.click(screen.getByTestId('settings-close'))],
    ['Escape', () => fireEvent.keyDown(screen.getByTestId('settings'), { key: 'Escape' })],
    ['a press on the ground', () => fireEvent.mouseDown(screen.getByTestId('settings-scrim'))],
  ])('⛔ (3) closing by %s is Cancel: nothing written, the preview put back', (_way, close) => {
    opened();
    const { commit, revert } = staged();
    close();
    expect(commit).not.toHaveBeenCalled();
    expect(revert).toHaveBeenCalledTimes(1);
    expect(useSettingsOpen.getState().open).toBe(false);
  });

  it('⛔ Restore Defaults stages the open panel’s defaults; Apply writes them', async () => {
    const commit = vi.fn();
    opened('export');
    act(() => {
      useSettingsDraft.getState().register('export', () => {
        stageSetting('export', 'export.test', 'default', { commit });
      });
    });
    fireEvent.click(screen.getByTestId('settings-restore'));
    expect(commit).not.toHaveBeenCalled();
    expect(screen.getByTestId('settings-apply')).toBeEnabled();
    fireEvent.click(screen.getByTestId('settings-apply'));
    await waitFor(() => {
      expect(commit).toHaveBeenCalledTimes(1);
    });
  });

  it('offers Restore Defaults only on a panel with settings of its own', () => {
    opened('about');
    expect(screen.getByTestId('settings-restore')).toBeDisabled();
  });
});
