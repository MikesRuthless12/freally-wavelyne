/**
 * ⛔⛔ **WAVELYNE RETRO RECORD, THE PAGE'S HALF** — TASK-481–483: the panel, the indicator that
 * cannot be hidden, the in-app key through the one shortcut table, and the opt-in global hotkey
 * and tray in Settings ▸ Recording.
 *
 * ⚠ The backend is the seam's mock (`callBackendResult`): what Rust answers is
 * `crates/wavelyne-app/src/retro.rs`' and `src-tauri/src/retro.rs`', tested there.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import i18n from '../../i18n';
import type { RetroStatus } from '../../bindings/RetroStatus';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn<
    (
      command: string,
      args?: Record<string, unknown>,
    ) => Promise<{ value?: unknown; error?: string }>
  >(() => Promise.resolve({})),
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { RetroIndicator } = await import('./RetroIndicator');
const { RetroRecord } = await import('./RetroRecord');
const { RecordingSection } = await import('../settings/RecordingSection');
const { applySettings, useSettingsDraft } = await import('../../state/settingsDraft');
const state = await import('../../retro/state');
const { actionFor, defaultChordFor, SHORTCUTS } = await import('../../lib/shortcuts');

/** A status, as `retro_status` answers it. */
function status(
  patch: Partial<RetroStatus> = {},
  settings: Partial<RetroStatus['settings']> = {},
): RetroStatus {
  return {
    state: 'off',
    settings: {
      consented: true,
      seconds: 300,
      format: 'i24',
      mode: 'always',
      firstLane: 0,
      stereo: true,
      skipSilence: false,
      maxGap: 1.5,
      keySaves: 0,
      destination: 'clip',
      footswitch: null,
      thresholdDb: null,
      globalHotkey: false,
      tray: false,
      ...settings,
    },
    heldSeconds: 0,
    capacitySeconds: 0,
    ramBytes: 0,
    ramForSettings: 172_800_000,
    oldest: 0,
    newest: 0,
    rate: 48_000,
    channels: 2,
    levelDb: null,
    floorDb: null,
    thresholdDb: -61,
    gateOpen: false,
    calibrating: false,
    dropped: 0,
    midiHeld: 0,
    silentMs: 0,
    noInput: false,
    device: 'Test Interface',
    inputChannels: 2,
    learning: false,
    saves: 0,
    attempts: 0,
    lastSaved: null,
    hotkeyRegistered: false,
    triggerProblem: null,
    problem: null,
    ...patch,
  };
}

const CAPTURING = status({
  state: 'capturing',
  heldSeconds: 192,
  capacitySeconds: 300,
  ramBytes: 172_800_000,
  oldest: 0,
  newest: 192 * 48_000,
});

/** Every call the page made, by command. */
function calls(command: string): Record<string, unknown>[] {
  return callBackendResult.mock.calls
    .filter(([name]) => name === command)
    .map(([, args]) => args ?? {});
}

beforeEach(() => {
  useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
  callBackendResult.mockReset();
  callBackendResult.mockImplementation(() => Promise.resolve({}));
  state.resetRetro();
});

afterEach(() => {
  state.resetRetro();
});

describe('the indicator', () => {
  it('⛔ is drawn while capturing, with its word, the time held and the memory it takes', () => {
    act(() => state.useRetro.setState({ status: CAPTURING }));
    render(<RetroIndicator />);
    const indicator = screen.getByTestId('retro-indicator');
    expect(indicator.getAttribute('data-state')).toBe('capturing');
    expect(indicator.textContent).toContain(i18n.t('retro.state.capturing'));
    expect(indicator.textContent).toContain('3:12');
    expect(indicator.textContent).toContain('172.8 MB');
    // ⛔ Portalled to the body: no panel's stacking context can clip it.
    expect(indicator.parentElement).toBe(document.body);
  });

  /**
   * ⛔ Gemini's review (2026-12-01), B-17: a detached panel window draws the indicator too, but no
   * Retro panel: its click set `open` in that window's own store, which drew nothing and kept the
   * window polling five times a second until it closed.
   */
  it('⛔ in a detached window it shows the state and offers no click that opens nothing', () => {
    act(() => state.useRetro.setState({ status: CAPTURING }));
    render(<RetroIndicator opens={false} />);
    const indicator = screen.getByTestId('retro-indicator');
    expect(indicator.textContent).toContain(i18n.t('retro.state.capturing'));
    expect(indicator.querySelectorAll('button')).toHaveLength(0);
    expect(state.useRetro.getState().open).toBe(false);
  });

  it('⛔ has nothing that hides it: its one control opens the panel', () => {
    act(() => state.useRetro.setState({ status: CAPTURING }));
    render(<RetroIndicator />);
    const buttons = screen.getByTestId('retro-indicator').querySelectorAll('button');
    expect(buttons).toHaveLength(1);
    fireEvent.click(buttons[0]!);
    expect(state.useRetro.getState().open).toBe(true);
    // ⚠ And the indicator is still there with the panel open over the window.
    expect(screen.getByTestId('retro-indicator')).toBeTruthy();
  });

  it('⛔ sits above every modal scrim the page has', () => {
    const css = (file: string) => readFileSync(join(__dirname, file), 'utf8');
    const layer = (text: string, selector: string) => {
      const block = text.slice(text.indexOf(`${selector} {`));
      return Number(/z-index:\s*(\d+)/.exec(block.slice(0, block.indexOf('}')))?.[1] ?? '0');
    };
    const ours = layer(css('retro.css'), '.wavelyne-retro-indicator');
    const modal = css('../../styles/modal.css');
    const highest = Math.max(...[...modal.matchAll(/z-index:\s*(\d+)/g)].map((m) => Number(m[1])));
    expect(ours).toBeGreaterThan(highest);
  });

  it('is drawn while it holds what it heard, and not at all while off with nothing held', () => {
    act(() => state.useRetro.setState({ status: status({ state: 'holding', heldSeconds: 30 }) }));
    const { unmount } = render(<RetroIndicator />);
    expect(screen.getByTestId('retro-indicator').getAttribute('data-state')).toBe('holding');
    unmount();
    act(() => state.useRetro.setState({ status: status() }));
    render(<RetroIndicator />);
    expect(screen.queryByTestId('retro-indicator')).toBeNull();
  });

  it('says a save from outside the window — the foot-switch, the hotkey, the tray', () => {
    act(() => state.useRetro.setState({ status: CAPTURING }));
    render(<RetroIndicator />);
    act(() =>
      state.useRetro.setState({
        status: {
          ...CAPTURING,
          saves: 1,
          attempts: 1,
          lastSaved: {
            name: 'Wavelyne Retro Record 2026-11-04 14-22-07',
            seconds: 192,
            notes: 0,
            destination: 'clip',
            file: 'Wavelyne Retro Record 2026-11-04 14-22-07.wav',
            atTick: 7680,
            by: 'footswitch',
            problem: null,
          },
        },
      }),
    );
    expect(screen.getByTestId('retro-indicator-said').textContent).toBe(
      i18n.t('retro.saved', { name: 'Wavelyne Retro Record 2026-11-04 14-22-07', clock: '3:12' }),
    );
  });

  it('⛔ R6-6: says every refusal from outside the window, the same one twice as well', () => {
    // ▶ A save was said once per change of (saves, name, problem): a refusal counts no save and
    // names nothing, so the foot-switch refused twice for one reason was said the first time and
    // silent the second. ⚠ `attempts` counts every save asked, refused or not.
    vi.useFakeTimers();
    try {
      const refused = {
        name: '',
        seconds: 0,
        notes: 0,
        destination: 'clip' as const,
        file: null,
        atTick: null,
        by: 'footswitch',
        problem: 'retro.nothingInRange',
      };
      act(() => state.useRetro.setState({ status: CAPTURING }));
      render(<RetroIndicator />);
      act(() =>
        state.useRetro.setState({ status: { ...CAPTURING, attempts: 1, lastSaved: refused } }),
      );
      const said = i18n.t('retro.refused.nothingInRange');
      expect(screen.getByTestId('retro-indicator-said').textContent).toBe(said);
      act(() => {
        vi.advanceTimersByTime(5_000);
      });
      expect(screen.queryByTestId('retro-indicator-said')).toBeNull();
      // ⛔ Pressed again, and refused again for the same reason: said again.
      act(() =>
        state.useRetro.setState({
          status: { ...CAPTURING, attempts: 2, lastSaved: { ...refused } },
        }),
      );
      expect(screen.queryByTestId('retro-indicator-said')?.textContent).toBe(said);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('the panel', () => {
  it('⛔ asks first: nothing listens before the yes, and the yes starts capture', async () => {
    const asked = status({}, { consented: false });
    callBackendResult.mockImplementation((command) =>
      Promise.resolve(command === 'retro_status' ? { value: asked } : { value: asked }),
    );
    act(() => state.useRetro.setState({ status: asked, open: true }));
    render(<RetroRecord />);
    expect(screen.getByTestId('retro-consent')).toBeTruthy();
    expect(screen.queryByTestId('retro-capture')).toBeNull();
    expect(screen.getByTestId('retro-privacy').textContent).toBe(i18n.t('retro.privacy'));
    fireEvent.click(screen.getByTestId('retro-allow'));
    await waitFor(() => expect(calls('retro_capture')).toHaveLength(1));
    expect(calls('retro_set')[0]?.settings).toMatchObject({ consented: true });
    expect(calls('retro_capture')[0]).toMatchObject({ on: true });
  });

  it('turns capture on and off, wipes, and says the memory held', async () => {
    act(() => state.useRetro.setState({ status: CAPTURING, open: true }));
    render(<RetroRecord />);
    expect(screen.getByTestId('retro-ram').textContent).toBe('172.8 MB');
    expect(screen.getByTestId('retro-held').textContent).toBe('3:12');
    const capture = screen.getByTestId('retro-capture');
    expect(capture.getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(capture);
    await waitFor(() => expect(calls('retro_capture')[0]).toMatchObject({ on: false }));
    fireEvent.click(screen.getByTestId('retro-wipe'));
    await waitFor(() => expect(calls('retro_wipe')).toHaveLength(1));
  });

  it('⛔ the main key is disabled with nothing held, and says why', () => {
    act(() => state.useRetro.setState({ status: status({ state: 'capturing' }), open: true }));
    render(<RetroRecord />);
    expect(screen.getByTestId('retro-save').hasAttribute('disabled')).toBe(true);
    expect(screen.getByText(i18n.t('retro.saveDisabled'))).toBeTruthy();
  });

  it('⛔ C8 (488.2): warns on the format and the input that a change now wipes what is held — and only while something is', () => {
    // ▶ `retro.rs`' `set()` starts the buffer again for a new length, format or input lane
    // while something is held, and its doc says the panel warns before it is applied; only the
    // length's hint did, so a new format or input wiped every held minute without a word.
    const hintOf = (testId: string) =>
      screen.getByTestId(testId).closest('[data-hint]')?.getAttribute('data-hint') ?? null;
    act(() => state.useRetro.setState({ status: CAPTURING, open: true }));
    const { unmount } = render(<RetroRecord />);
    expect(hintOf('retro-format'), 'the format').toBe(i18n.t('retro.wipesHeldHint'));
    expect(hintOf('retro-input'), 'the input').toBe(i18n.t('retro.wipesHeldHint'));
    expect(hintOf('retro-length'), 'the length').toBe(i18n.t('retro.lengthHint'));
    unmount();
    // ⚠ Nothing held, nothing to lose: no warning.
    act(() => state.useRetro.setState({ status: status({ state: 'capturing' }), open: true }));
    render(<RetroRecord />);
    expect(hintOf('retro-format')).toBeNull();
    expect(hintOf('retro-input')).toBeNull();
  });

  it('saves a choice drawn on the waveform, and lands it through the seam', async () => {
    callBackendResult.mockImplementation((command) =>
      Promise.resolve(
        command === 'retro_save'
          ? {
              value: {
                saved: {
                  name: 'Wavelyne Retro Record 2026-11-04 14-22-07',
                  seconds: 4,
                  notes: 1,
                  destination: 'clip',
                  file: 'x.wav',
                  atTick: 7680,
                  by: 'panel',
                  problem: null,
                },
                seam: null,
              },
            }
          : { value: CAPTURING },
      ),
    );
    act(() =>
      state.useRetro.setState({
        status: CAPTURING,
        open: true,
        selection: { from: 48_000, to: 240_000 },
      }),
    );
    render(<RetroRecord />);
    expect(screen.getByTestId('retro-save').textContent).toBe(i18n.t('retro.saveSelection'));
    fireEvent.click(screen.getByTestId('retro-save'));
    await waitFor(() => expect(calls('retro_save')).toHaveLength(1));
    expect(calls('retro_save')[0]?.ask).toMatchObject({
      range: 'selection',
      from: 48_000,
      to: 240_000,
    });
  });

  it('keeps the selection reachable from the keyboard', () => {
    act(() =>
      state.useRetro.setState({
        status: CAPTURING,
        open: true,
        wave: { from: 0, to: 192 * 48_000, rate: 48_000, peaks: [[-0.5, 0.5]] },
      }),
    );
    render(<RetroRecord />);
    const wave = screen.getByTestId('retro-wave');
    expect(wave.tabIndex).toBe(0);
    fireEvent.keyDown(wave, { key: 'ArrowLeft', shiftKey: true });
    const chosen = state.useRetro.getState().selection;
    expect(chosen).not.toBeNull();
    expect((chosen!.to - chosen!.from) / 48_000).toBe(11);
    fireEvent.keyDown(wave, { key: 'Escape' });
    expect(state.useRetro.getState().selection).toBeNull();
  });

  it('⛔ R6-5: the waveform’s times read the way it is drawn, in a right-to-left language too', () => {
    // ▶ The canvas draws the oldest at the left and the newest at the right in every language
    // (it does not mirror, as no timeline here does), and the pointer and the arrows move by
    // that. Its axis was a flex row, which `dir="rtl"` (Arabic is one of the eighteen) mirrors:
    // `−5:00` at the right edge over the newest audio, `0:00` at the left over the oldest.
    // ⚠ jsdom lays nothing out, so the rule itself is read (`thumbrtl.test.ts`'s way).
    const css = readFileSync(join(__dirname, 'retro.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    const axis = /(?:^|\n)\.wavelyne-retro-wave-axis\s*\{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(axis).toMatch(/(?:^|[\s;])direction:\s*ltr\s*;/);
  });

  it('says what a refusal is, in the producer’s language', () => {
    expect(state.refusalOf('retro.nothingHeld')).toBe(i18n.t('retro.refused.nothingHeld'));
    expect(state.refusalOf('retro.hotkeyTaken')).toBe(i18n.t('retro.refused.hotkeyTaken'));
    expect(state.refusalOf('a disk fell over')).toBe('a disk fell over');
  });
});

describe('the triggers', () => {
  it('⛔ the in-app key is one entry in the one table, colliding with nothing', () => {
    expect(defaultChordFor('transport.retroSave')).toBe('Mod+Shift+R');
    const same = SHORTCUTS.filter(
      (shortcut) => shortcut.chord === 'Mod+Shift+R' && shortcut.id !== 'transport.retroSave',
    );
    expect(same).toEqual([]);
    const press = new KeyboardEvent('keydown', {
      key: 'R',
      ctrlKey: true,
      metaKey: false,
      shiftKey: true,
    });
    const pressMac = new KeyboardEvent('keydown', { key: 'R', metaKey: true, shiftKey: true });
    expect([actionFor(press, () => true), actionFor(pressMac, () => true)]).toContain(
      'transport.retroSave',
    );
  });

  it('⛔ with nothing held, the key opens the panel instead of doing nothing', async () => {
    act(() => state.useRetro.setState({ status: status() }));
    await state.saveRetroByKey();
    expect(state.useRetro.getState().open).toBe(true);
    expect(calls('retro_save')).toHaveLength(0);
  });

  it('with something held, the key saves what one press saves', async () => {
    act(() => state.useRetro.setState({ status: CAPTURING }));
    await state.saveRetroByKey();
    expect(calls('retro_save')[0]?.ask).toMatchObject({ range: 'key', by: 'key' });
  });

  it('⛔ the global hotkey and the tray are off until their switches are turned on', async () => {
    act(() => state.useRetro.setState({ status: status() }));
    render(<RecordingSection />);
    const hotkey = screen.getByTestId('retro-global-hotkey');
    const tray = screen.getByTestId('retro-tray');
    expect(hotkey.getAttribute('aria-checked')).toBe('false');
    expect(tray.getAttribute('aria-checked')).toBe('false');
    expect(calls('retro_triggers')).toHaveLength(0);
    fireEvent.click(hotkey);
    // ⛔ Staged in Settings, handed to the engine by Apply (2026-11-17).
    expect(calls('retro_triggers')).toHaveLength(0);
    await act(() => applySettings());
    await waitFor(() => expect(calls('retro_triggers')).toHaveLength(1));
    // ⛔ The system's key is the table's own chord, and the tray speaks the page's language.
    expect(calls('retro_triggers')[0]).toMatchObject({
      hotkey: true,
      tray: false,
      chord: 'Mod+Shift+R',
      labels: {
        tooltip: i18n.t('retro.tray.tooltip'),
        save: i18n.t('retro.tray.save'),
        show: i18n.t('retro.tray.show'),
      },
    });
  });
});
