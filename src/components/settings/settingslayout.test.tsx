/**
 * ⛔⛔ **SETTINGS, LAID OUT IN THE PASS'S STYLE** — THE LAYOUT PASS, TASK-437I
 * (owner, 2026-11-04: *"you just need to overall adjust the layout for "EVERY"
 * panel so that they are all modern and sleek, not just a bunch of buttons"*),
 * in his picked direction (`design-system/freally-wavelyne/MASTER.md`).
 *
 * - **The sections** are a recessed rail down the side — the chosen one a
 *   raised cap with a lit LED — one tab stop, the arrows moving AND choosing.
 * - **No long key is left in Settings.** Every action is a small icon with its
 *   name as its tooltip, or a worded text button; the labelled rows keep the
 *   native picker and the rendered switch. The one rendered key is the Updates
 *   page's *Install and restart*, and only while there is an update to install.
 * - **Nothing loses its name or its test id.**
 */

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PluginsState } from '../../bindings/PluginsState';
import { violations } from '../../test/axe';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  hasBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

const { Settings } = await import('./Settings');
const { GeneralSection } = await import('./GeneralSection');
const { AboutSection } = await import('./AboutSection');
const { MidiSection } = await import('./MidiSection');
const { PadController } = await import('./PadController');
const { PluginsSection } = await import('./PluginsSection');
const { ShortcutsSection } = await import('./ShortcutsSection');
const { UpdatesSection } = await import('./UpdatesSection');
const { CollaborationSection } = await import('./CollaborationSection');
const { useSettingsOpen } = await import('../../state/layout');
const { usePlugins } = await import('../../state/plugins');
const { useUpdates } = await import('../../state/updates');
const { DEFAULT_PADS } = await import('../../state/midi');
const { resetPreferencesForTest } = await import('../../state/preferences');
const { setChord, resetChord } = await import('../../lib/shortcuts');

/** Is this element a small icon key of the kit (a flush cap)? */
const isCap = (element: HTMLElement): boolean => element.classList.contains('wavelyne-kit-cap');
/** Is this a worded lesser action (the pass's text button)? */
const isText = (element: HTMLElement): boolean => element.classList.contains('wavelyne-textbutton');

/** The rendered keys on screen. */
const keys = (): HTMLElement[] =>
  Array.from(document.querySelectorAll<HTMLElement>('.wavelyne-hard-button'));

beforeEach(() => {
  resetPreferencesForTest();
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined));
  hasBackend.mockReturnValue(true);
});

afterEach(() => {
  act(() => {
    useSettingsOpen.getState().setOpen(false);
  });
  useUpdates.setState({ phase: { kind: 'idle' } });
});

/** Settings, open at a section. */
async function openAt(
  section: Parameters<ReturnType<typeof useSettingsOpen.getState>['setSection']>[0],
) {
  act(() => {
    useSettingsOpen.getState().setSection(section);
    useSettingsOpen.getState().setOpen(true);
  });
  render(<Settings />);
  return screen.findByTestId('settings');
}

describe('⛔ the sections, a rail down the side', () => {
  it('is a recessed rail of tabs, each with its LED, the chosen one the only tab stop', async () => {
    await openAt('audio');
    const rail = screen.getByRole('tablist');
    expect(rail).toHaveClass('wavelyne-kit-tabs');
    expect(rail).toHaveClass('wavelyne-kit-well');
    expect(rail).toHaveAttribute('aria-orientation', 'vertical');
    expect(rail).toHaveAccessibleName();
    const tabs = within(rail).getAllByRole('tab');
    expect(tabs.length).toBe(14);
    for (const tab of tabs) {
      expect(tab).toHaveClass('wavelyne-kit-tab');
      expect(tab.querySelector('.wavelyne-kit-led')).not.toBeNull();
      expect(tab).toHaveAttribute('aria-controls', 'settings-tabpanel');
    }
    const audio = screen.getByTestId('settings-tab-audio');
    expect(audio).toHaveAttribute('aria-selected', 'true');
    expect(audio).toHaveAttribute('tabindex', '0');
    expect(tabs.filter((tab) => tab.getAttribute('tabindex') === '0')).toEqual([audio]);
    expect(screen.getByRole('tabpanel')).toHaveAttribute('id', 'settings-tabpanel');
  });

  it('⛔ the arrows move along it and choose, Home and End go to its ends, and it wraps', async () => {
    await openAt('general');
    const general = screen.getByTestId('settings-tab-general');
    general.focus();
    fireEvent.keyDown(general, { key: 'ArrowDown' });
    expect(useSettingsOpen.getState().section).toBe('audio');
    expect(document.activeElement).toBe(screen.getByTestId('settings-tab-audio'));

    fireEvent.keyDown(document.activeElement as Element, { key: 'End' });
    expect(useSettingsOpen.getState().section).toBe('about');
    expect(document.activeElement).toBe(screen.getByTestId('settings-tab-about'));

    // ⚠ Past the end, back to the start.
    fireEvent.keyDown(document.activeElement as Element, { key: 'ArrowDown' });
    expect(useSettingsOpen.getState().section).toBe('general');

    fireEvent.keyDown(document.activeElement as Element, { key: 'ArrowUp' });
    expect(useSettingsOpen.getState().section).toBe('about');

    fireEvent.keyDown(document.activeElement as Element, { key: 'Home' });
    expect(useSettingsOpen.getState().section).toBe('general');
    expect(document.activeElement).toBe(general);
  });

  it('a press on a tab still chooses it', async () => {
    await openAt('general');
    fireEvent.click(screen.getByTestId('settings-tab-midi'));
    expect(useSettingsOpen.getState().section).toBe('midi');
    expect(screen.getByTestId('settings-panel-midi')).toBeInTheDocument();
  });

  it('closes on a small icon named Close settings, with Escape as its shortcut', async () => {
    await openAt('general');
    const close = screen.getByTestId('settings-close');
    expect(isCap(close)).toBe(true);
    expect(close).toHaveAccessibleName('Close settings');
    expect(close).toHaveAttribute('data-tip', 'Close settings');
    expect(close).toHaveAttribute('data-tip-key', 'Escape');
    expect(close).not.toHaveAttribute('title');
    expect(close.textContent).toBe('');
    fireEvent.click(close);
    expect(useSettingsOpen.getState().open).toBe(false);
  });
});

describe('⛔ no long key is left in Settings', () => {
  it.each([
    'general',
    'audio',
    'midi',
    'plugins',
    'recording',
    'export',
    'appearance',
    'language',
    'collaboration',
    'shortcuts',
    'updates',
    'credits',
    'about',
  ] as const)('the %s page draws no rendered key', async (section) => {
    await openAt(section);
    await waitFor(() => {
      expect(screen.getByTestId(`settings-panel-${section}`)).toBeInTheDocument();
    });
    expect(keys()).toEqual([]);
  });
});

describe('General — the crash notice', () => {
  it('opens the folder from a small icon and dismisses from a text button', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'crash_list'
          ? [{ name: 'panic-2000.txt', at: 2000, kind: 'panic' }]
          : undefined,
      ),
    );
    render(<GeneralSection />);
    const open = await screen.findByTestId('crash-open-folder');
    expect(isCap(open)).toBe(true);
    expect(open).toHaveAccessibleName('Open the reports folder');
    expect(open).toHaveAttribute('data-tip', 'Open the reports folder');
    const dismiss = screen.getByTestId('crash-dismiss');
    expect(isText(dismiss)).toBe(true);
    expect(dismiss).toHaveTextContent('Dismiss');
    expect(keys()).toEqual([]);
  });
});

describe('About', () => {
  it('opens the agreement from a worded text button', () => {
    render(<AboutSection />);
    const view = screen.getByTestId('about-view-agreement');
    expect(isText(view)).toBe(true);
    expect(view).toHaveTextContent('View the agreement');
    expect(keys()).toEqual([]);
  });

  /**
   * ⛔ The owner, 2026-12-04: AGPL-3.0-only, with a closed-source commercial licence on request.
   * The About page says so, with the address to ask.
   */
  it('says the licence, and where a commercial licence is asked for', () => {
    render(<AboutSection />);
    const licence = screen.getByTestId('about-licence');
    expect(licence).toHaveTextContent('GNU AGPL, version 3 only');
    expect(licence).toHaveTextContent('freallyproducts@gmail.com');
  });
});

describe('MIDI', () => {
  it('looks for ports again from a small icon beside the input, named Refresh', async () => {
    render(<MidiSection />);
    const refresh = await screen.findByTestId('midi-refresh');
    expect(isCap(refresh)).toBe(true);
    expect(refresh).toHaveAccessibleName('Refresh');
    // ⚠ Beside the list it refreshes, not at the page's foot.
    expect(screen.getByTestId('midi-ports').contains(refresh)).toBe(true);
    fireEvent.click(refresh);
    await waitFor(() => {
      expect(callBackend.mock.calls.some(([command]) => command === 'midi_inputs')).toBe(true);
    });
  });

  it('the pads: Learn and Cancel are worded text buttons, Forget a small icon', async () => {
    const { rerender } = render(<PadController pads={DEFAULT_PADS} />);
    const learn = screen.getByTestId('midi-pads-learn');
    expect(isText(learn)).toBe(true);
    expect(learn).toHaveTextContent('Learn');
    const forget = screen.getByTestId('midi-pads-forget');
    expect(isCap(forget)).toBe(true);
    expect(forget).toHaveAccessibleName('Forget');
    // ⛔ Nothing learned: disabled, and its tooltip says why.
    expect(forget).toBeDisabled();
    expect(forget.getAttribute('data-tip') ?? '').toMatch(/Not learned/);
    rerender(
      <PadController
        pads={{
          ...DEFAULT_PADS,
          learned: [36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51],
        }}
      />,
    );
    expect(screen.getByTestId('midi-pads-forget')).toBeEnabled();

    fireEvent.click(learn);
    const cancel = await screen.findByTestId('midi-pads-cancel');
    expect(isText(cancel)).toBe(true);
    expect(cancel).toHaveTextContent('Cancel');
    expect(keys()).toEqual([]);
  });
});

describe('Plugins — where a scan looks', () => {
  const MINE = 'D:/My Plugins';
  function show(extra: Partial<PluginsState> = {}): void {
    usePlugins.setState({
      loaded: true,
      problem: undefined,
      state: {
        folders: [
          { path: 'C:/VST3', format: 'vst3', source: 'standard', enabled: true, missing: false },
          { path: MINE, format: null, source: 'user', enabled: true, missing: false },
        ],
        foldersRemaining: 4,
        index: { plugins: [], blocked: [] },
        scanning: null,
        ...extra,
      },
    });
  }

  it('adds a folder from a small icon, which says why when five is the limit', () => {
    show({ foldersRemaining: 0 });
    render(<PluginsSection />);
    const add = screen.getByTestId('plugin-path-add');
    expect(isCap(add)).toBe(true);
    expect(add).toHaveAccessibleName('Add folder…');
    expect(add).toBeDisabled();
    expect((add.getAttribute('data-tip') ?? '').toLowerCase()).toContain('five');
    expect(add).not.toHaveAttribute('title');
  });

  it('removes your own folder from a small icon named Remove', () => {
    show();
    render(<PluginsSection />);
    const remove = screen.getByTestId(`plugin-path-remove-${MINE}`);
    expect(isCap(remove)).toBe(true);
    expect(remove).toHaveAccessibleName('Remove');
  });
});

describe('Shortcuts', () => {
  afterEach(() => {
    resetChord('panel.room');
  });

  it('resets a chord from a small icon, never the ↺ character, and says why when it cannot', () => {
    render(<ShortcutsSection />);
    const reset = screen.getByTestId('shortcut-reset-panel.room');
    expect(isCap(reset)).toBe(true);
    expect(reset.textContent).not.toContain('↺');
    expect(reset).toHaveAccessibleName(/^Reset .+ to its default$/);
    expect(reset).toBeDisabled();
    expect(reset.getAttribute('data-tip') ?? '').toContain('already the default');
    expect(reset).not.toHaveAttribute('title');
  });

  it('is enabled once the chord is changed, and puts the shipped one back', () => {
    act(() => {
      setChord('panel.room', 'Mod+Shift+F9');
    });
    render(<ShortcutsSection />);
    const reset = screen.getByTestId('shortcut-reset-panel.room');
    expect(reset).toBeEnabled();
    fireEvent.click(reset);
    expect(screen.getByTestId('shortcut-reset-panel.room')).toBeDisabled();
  });
});

describe('Updates', () => {
  it('checks from a small icon beside when it last looked', () => {
    render(<UpdatesSection />);
    const check = screen.getByTestId('updates-check');
    expect(isCap(check)).toBe(true);
    expect(check).toHaveAccessibleName('Check for updates');
    const row = screen.getByTestId('updates-last-checked').closest('.wavelyne-field-row');
    expect(row?.contains(check)).toBe(true);
    expect(keys()).toEqual([]);
  });

  it('⛔ an update found: Install and restart is the page’s one rendered key, Not now a text button', () => {
    useUpdates.setState({
      phase: {
        kind: 'found',
        reason: 'pressed',
        offer: { version: '9.9.9', date: '2026-11-04', notes: 'Faster.', declaredBytes: null },
      },
    });
    render(<UpdatesSection />);
    const install = screen.getByTestId('updates-install');
    expect(keys()).toEqual([install]);
    expect(install).toHaveAttribute('data-primary', 'true');
    const notNow = screen.getByTestId('updates-not-now');
    expect(isText(notNow)).toBe(true);
    expect(notNow).toHaveTextContent('Not now');
  });
});

describe('Collaboration — what this machine can do', () => {
  it('⛔ says each fact with the family’s tick or cross, never an emoji', () => {
    render(<CollaborationSection />);
    const list = screen.getByTestId('media-support');
    expect(list.textContent ?? '').not.toMatch(/[\u2705\u274c]/u);
    for (const row of within(list).getAllByRole('listitem')) {
      expect(row.querySelector('svg')).not.toBeNull();
    }
  });
});

describe.each(['dark', 'light'] as const)(
  '⛔ axe over the laid-out Settings — %s theme',
  (theme) => {
    beforeEach(() => {
      document.documentElement.dataset.theme = theme;
    });
    afterEach(() => {
      delete document.documentElement.dataset.theme;
    });

    it.each(['general', 'midi', 'plugins', 'shortcuts', 'updates', 'about'] as const)(
      'the %s page',
      async (section) => {
        usePlugins.setState({
          loaded: true,
          problem: undefined,
          state: {
            folders: [
              { path: 'D:/Mine', format: null, source: 'user', enabled: true, missing: false },
            ],
            foldersRemaining: 4,
            index: { plugins: [], blocked: [] },
            scanning: null,
          },
        });
        await openAt(section);
        await waitFor(() => {
          expect(screen.getByTestId(`settings-panel-${section}`)).toBeInTheDocument();
        });
        expect(await violations()).toEqual([]);
      },
    );
  },
);
