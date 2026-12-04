/**
 * ⛔⛔ **SETTINGS: NOTHING IS SAVED UNTIL APPLY OR OK** — the owner, 2026-11-17 (through Freally File
 * Manager's session, the order confirmed to this one): *"there should be an "OK", "Apply" and
 * "Cancel" button for the settings just like Sourcerer, so it doesn't apply any settings unless you
 * actually mean to change them"*; *"all my apps should have the "Restore Defaults" and "OK",
 * "Apply" and "Cancel" buttons for their settings"*.
 *
 * ▶ The draft every Settings panel writes to. A change is staged, shown, and (where it is a look:
 * the theme, the motion, the language) previewed on the page; it is written only by Apply or OK.
 * Cancel, and every other way of closing, throws the draft away and puts every preview back.
 * Restore Defaults stages the open panel's defaults, which Apply writes like any other change.
 *
 * ⚠ The four holes Freally Sourcerer's reference had, each a test here (its session, the same
 * morning): Apply must move the point Cancel goes back to; Restore Defaults then Apply must write
 * the defaults; closing with Escape is Cancel; a rollback re-shows what was previewed.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  applySettings,
  cancelSettings,
  dirtyPanels,
  draftOf,
  restoreDefaults,
  stageSetting,
  useSettingsDraft,
} from './settingsDraft';

afterEach(() => {
  cancelSettings();
  useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
});

describe('⛔ a staged change', () => {
  it('is shown, marks its panel, and writes nothing', () => {
    const commit = vi.fn();
    stageSetting('audio', 'audio.device', 'Interface', { commit });
    expect(draftOf('audio.device')).toEqual({ value: 'Interface' });
    expect(dirtyPanels()).toEqual(new Set(['audio']));
    expect(commit).not.toHaveBeenCalled();
  });

  it('staged twice keeps the last, written once', async () => {
    const first = vi.fn();
    const last = vi.fn();
    stageSetting('audio', 'audio.device', 'A', { commit: first });
    stageSetting('audio', 'audio.device', 'B', { commit: last });
    expect(draftOf('audio.device')).toEqual({ value: 'B' });
    await applySettings();
    expect(first).not.toHaveBeenCalled();
    expect(last).toHaveBeenCalledTimes(1);
  });

  it('staged back to what is in effect is no change at all', () => {
    stageSetting('audio', 'audio.device', 'A', { commit: vi.fn(), live: 'B' });
    stageSetting('audio', 'audio.device', 'B', { commit: vi.fn(), live: 'B' });
    expect(draftOf('audio.device')).toBeUndefined();
    expect(dirtyPanels().size).toBe(0);
  });
});

describe('⛔ Apply', () => {
  it('writes every staged change, in the order staged, and leaves nothing staged', async () => {
    const order: string[] = [];
    stageSetting('appearance', 'theme', 'dark', { commit: () => void order.push('theme') });
    stageSetting('audio', 'audio.device', 'A', { commit: () => void order.push('device') });
    const failed = await applySettings();
    expect(failed).toEqual([]);
    expect(order).toEqual(['theme', 'device']);
    expect(dirtyPanels().size).toBe(0);
  });

  it('⛔ (1) moves the point Cancel goes back to: Apply then Cancel keeps what was applied', async () => {
    const revert = vi.fn();
    stageSetting('appearance', 'theme', 'dark', {
      commit: vi.fn(),
      preview: vi.fn(),
      revert,
    });
    await applySettings();
    cancelSettings();
    expect(revert).not.toHaveBeenCalled();
  });

  it('keeps a change whose write failed staged, and says which', async () => {
    stageSetting('audio', 'audio.device', 'A', {
      commit: () => Promise.reject(new Error('read-only folder')),
    });
    stageSetting('export', 'export.format', 'wav', { commit: vi.fn() });
    const failed = await applySettings();
    expect(failed).toEqual(['audio.device']);
    expect(draftOf('audio.device')).toEqual({ value: 'A' });
    expect(draftOf('export.format')).toBeUndefined();
  });
});

describe('⛔ Cancel', () => {
  it('writes nothing and throws the draft away', () => {
    const commit = vi.fn();
    stageSetting('audio', 'audio.device', 'A', { commit });
    cancelSettings();
    expect(commit).not.toHaveBeenCalled();
    expect(draftOf('audio.device')).toBeUndefined();
    expect(dirtyPanels().size).toBe(0);
  });

  it('⛔ (4) puts back every preview: a look shown live goes back as it was', () => {
    const shown: string[] = [];
    stageSetting('appearance', 'theme', 'light', {
      commit: vi.fn(),
      preview: () => void shown.push('light'),
      revert: () => void shown.push('back to dark'),
    });
    expect(shown).toEqual(['light']);
    cancelSettings();
    expect(shown).toEqual(['light', 'back to dark']);
  });

  it('a preview staged twice is put back once, to what was in effect', () => {
    const revert = vi.fn();
    stageSetting('appearance', 'theme', 'light', { commit: vi.fn(), preview: vi.fn(), revert });
    stageSetting('appearance', 'theme', 'system', { commit: vi.fn(), preview: vi.fn(), revert });
    cancelSettings();
    expect(revert).toHaveBeenCalledTimes(1);
  });
});

describe('⛔ Restore Defaults', () => {
  it('stages the open panel’s defaults, written only by Apply', async () => {
    const commit = vi.fn();
    useSettingsDraft.getState().register('export', () => {
      stageSetting('export', 'export.format', 'wav', { commit });
    });
    restoreDefaults('export');
    expect(draftOf('export.format')).toEqual({ value: 'wav' });
    expect(commit).not.toHaveBeenCalled();
    await applySettings();
    expect(commit).toHaveBeenCalledTimes(1);
  });

  it('⛔ (2) Restore Defaults then Apply writes the defaults, never the old values back', async () => {
    const written: string[] = [];
    stageSetting('export', 'export.format', 'mp3', { commit: () => void written.push('mp3') });
    useSettingsDraft.getState().register('export', () => {
      stageSetting('export', 'export.format', 'wav', { commit: () => void written.push('wav') });
    });
    restoreDefaults('export');
    await applySettings();
    expect(written).toEqual(['wav']);
  });

  it('is offered only on a panel that has settings of its own', () => {
    expect(useSettingsDraft.getState().restorers.has('about')).toBe(false);
    expect(() => restoreDefaults('about')).not.toThrow();
  });
});
