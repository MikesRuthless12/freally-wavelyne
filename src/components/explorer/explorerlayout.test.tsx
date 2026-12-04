/**
 * ⛔⛔ **THE EXPLORER AND THE BROWSER, LAID OUT** — THE LAYOUT PASS, TASK-437I (the owner,
 * 2026-11-04: *"you just need to overall adjust the layout for "EVERY" panel so that they are all
 * modern and sleek, not just a bunch of buttons"*), in his picked direction
 * (`design-system/freally-wavelyne/MASTER.md`, direction C).
 *
 * | **One main key per state** | the home screen: *Choose folder*; My Sounds: *Save sound*; PACK: *Export*; every shelf, Plugins, Chains, a folder of files and the player: none |
 * | **The rest small** | the arrows, Rescan, every row's Hear, PACK, Add and Load, PACK's Swap and Remove, a sound's Remove, Clear filters, the player's Play/Pause and Stop: named icons with their names as tooltips; *Import as parts…* and a blocked plugin's *Try again*: text buttons |
 * | **On and off are icon toggles** | a row's star, the player's Loop — `aria-pressed`, the LED pip |
 * | **One of a few is a segmented switch** | the pitch-mod pills (Any · Pitch mod · No pitch mod), the player's direction (backwards · forwards) |
 * | **Several of many is a multi-select dropdown** | the families and the parts |
 * | **No native tooltip** | every path, name and reason on the kit's `data-tip` |
 *
 * ⚠ Nothing lost: every test id, every name, every handler is the one the long keys and pills
 * had. ⚠ Kick and Bass Match and Find Similar are their own panels, each with its own key, and
 * are not counted here (as the Room leaves out the phone's section).
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ChannelStrip } from '../../bindings/ChannelStrip';
import type { DeviceRow } from '../../bindings/DeviceRow';
import type { PackView } from '../../bindings/PackView';
import type { PluginsState } from '../../bindings/PluginsState';
import type { Soundbook } from '../../bindings/Soundbook';
import { expectTextButton, kitPick } from '../../test/kit';
import { violations } from '../../test/axe';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { resetBrowserForTest, useBrowser } = await import('../../state/browser');
const { resetChainsForTest } = await import('../../state/chains');
const { resetPackForTest, usePack } = await import('../../state/pack');
const { resetPluginsForTest, usePlugins, useRack } = await import('../../state/plugins');
const { resetPreviewForTest, usePreview } = await import('../../state/preview');
const { useMixer } = await import('../../state/seam');
const { resetSoundbookForTest } = await import('../../state/soundbook');
const { Browser } = await import('./Browser');
const { ExplorerPanel } = await import('./ExplorerPanel');
const { PackRack } = await import('./PackRack');
const { PreviewPlayer } = await import('./PreviewPlayer');

/** One factory instrument, as `browser_place` answers it. */
function instrument(at: number, family: string, pitchMod: boolean): DeviceRow {
  return {
    typeId: `factory.instrument${String(at)}`,
    name: `Instrument ${String(at)}`,
    whatItIs: `A ${family.toLowerCase()} instrument`,
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod,
    family,
    roles: ['melody'],
  };
}

const SHELF: readonly DeviceRow[] = [instrument(0, 'Keys', true), instrument(1, 'Strings', false)];

const SURGE = 'org.surge.xt';
const PLUGINS: PluginsState = {
  folders: [],
  foldersRemaining: 4,
  index: {
    plugins: [
      {
        descriptor: {
          identity: { uid: SURGE, name: 'Surge XT', vendor: 'Surge Synth Team', version: '1.3' },
          format: 'clap',
          path: 'D:/Plugins/Surge XT.clap',
          domain: 'instrument',
          hasEditor: true,
          whatItIs: '',
        },
        key: { path: 'D:/Plugins/Surge XT.clap', modified: 1, size: 1 },
      },
    ],
    blocked: [],
  },
  scanning: null,
};
const SURGE_ROW: DeviceRow = {
  typeId: SURGE,
  name: 'Surge XT',
  whatItIs: 'Surge Synth Team · clap',
  domain: 'instrument',
  canHear: false,
  needsSample: false,
  pitchMod: false,
  family: '',
  roles: [],
};

const SOUND = {
  id: 's1',
  name: 'Warm Cello',
  category: 'Strings',
  typeId: 'factory.cello',
  instrument: 'Cello',
  recipe: 'wavelyne:1:factory.cello:AAAA',
};

const ORCHID = 'D:\\Packs\\Orchid';

let served: readonly DeviceRow[] = SHELF;
let book: Soundbook = { stars: [], sounds: [] };
let pack: PackView = { slots: [], max: 25 };

const settle = async (): Promise<void> => {
  await act(async () => {
    for (let at = 0; at < 6; at += 1) await Promise.resolve();
  });
};

function answer(command: string): unknown {
  switch (command) {
    case 'browser_place':
      return [...served];
    case 'browser_library':
      return book;
    case 'pack_view':
      return pack;
    case 'browser_axes':
      return {
        families: ['Keys', 'Strings'],
        roles: [
          { role: 'melody', labelKey: 'roles.melody' },
          { role: 'chords', labelKey: 'roles.chords' },
        ],
      };
    case 'browser_chains':
      return [
        {
          id: 'overdriven-guitar',
          name: 'Overdriven Guitar',
          devices: ['Electric Guitar', 'Wavelyne Guitar Amp'],
        },
      ];
    case 'browser_home':
      return {
        places: [
          { place: 'instruments', labelKey: 'places.instruments', count: 2, needsNotes: true },
        ],
        roots: [{ path: ORCHID, name: 'Orchid', available: true }],
        kits: [],
      };
    case 'plugins_state':
      return PLUGINS;
    default:
      return undefined;
  }
}

function midiTrack(): void {
  useMixer.setState({
    selected: 'track-1',
    strips: [{ trackId: 'track-1', kind: 'midi' } as unknown as ChannelStrip],
  });
}

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  resetSoundbookForTest();
  resetPackForTest();
  resetChainsForTest();
  resetPluginsForTest();
  served = SHELF;
  book = { stars: [], sounds: [] };
  pack = { slots: [], max: 25 };
  callBackend.mockReset();
  callBackend.mockImplementation((command: string) => Promise.resolve(answer(command)));
  callBackendResult.mockReset();
  callBackendResult.mockImplementation(() => Promise.resolve({}));
  useRack.setState({
    view: {
      track: null,
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    },
    refusal: undefined,
  });
  useMixer.setState({ selected: null, strips: [] });
});

afterEach(() => {
  delete document.documentElement.dataset.theme;
});

/**
 * The rendered keys under `root` — ⚠ Kick and Bass Match's and Find Similar's are their own
 * panels' one key each, and are left out.
 */
function keys(root: HTMLElement = document.body): string[] {
  return [...root.querySelectorAll<HTMLElement>('.wavelyne-hard-button')]
    .filter(
      (key) =>
        key.closest('[data-testid="find-similar"], [data-testid="kick-bass-match"]') === null,
    )
    .map((key) => key.dataset['testid'] ?? '');
}

/** ⛔ A named icon: the kit's cap, its name said and shown as its tooltip. */
function expectIcon(id: string, name: string): HTMLElement {
  const icon = screen.getByTestId(id);
  expect(icon, id).toHaveClass('wavelyne-kit-cap');
  expect(icon, id).toHaveAccessibleName(name);
  expect(icon.getAttribute('data-tip') ?? '', id).toMatch(new RegExp(`^${escape(name)}`));
  expect(icon.querySelector('svg[data-glyph]'), `${id} draws a glyph of the family`).not.toBeNull();
  expect(icon, id).not.toHaveAttribute('title');
  return icon;
}

/** ⛔ An icon toggle: a named icon with `aria-pressed` and its LED pip. */
function expectToggle(id: string, name: string, on: boolean): HTMLElement {
  const toggle = expectIcon(id, name);
  expect(toggle, id).toHaveAttribute('aria-pressed', String(on));
  expect(toggle.querySelector('.wavelyne-kit-pip'), `${id} wears the LED pip`).not.toBeNull();
  return toggle;
}

/** A regular-expression literal of `text`. */
function escape(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/** ⛔ No native `title=` tooltip left under `root` (an SVG's own `<title>` is its name, not one). */
function nativeTitles(root: HTMLElement): string[] {
  return [...root.querySelectorAll<HTMLElement>('[title]')].map(
    (element) => element.dataset['testid'] ?? element.tagName,
  );
}

describe('the browser, state by state (TASK-437I)', () => {
  it('⛔ the home screen: ONE rendered key, Choose folder; Import as parts… a text button; the arrows icons', async () => {
    render(<Browser />);
    await settle();

    expect(keys()).toEqual(['browser-add-folder']);
    expect(screen.getByTestId('browser-add-folder')).toHaveAttribute('data-primary', 'true');
    expect(screen.getByTestId('browser-add-folder')).toHaveTextContent('Choose folder');

    const intake = expectTextButton('browser-import-parts', 'Import as parts…');
    expect(intake).toHaveAttribute('data-hint');

    // ⛔ § 2 rule 4: both arrows always drawn, disabled at the ends — icons now.
    expect(expectIcon('explorer-back', 'Back')).toBeDisabled();
    expect(expectIcon('explorer-forward', 'Forward')).toBeDisabled();

    // ⛔ The path of a folder rides on the kit's tooltip, never a native one.
    const root = screen.getByTestId('browser-root');
    expect(root).toHaveAttribute('data-tip', ORCHID);
    expect(nativeTitles(screen.getByTestId('browser'))).toEqual([]);
  });

  it('⛔ a shelf of instruments: no rendered key; each row’s Hear, Star, PACK and Add are icons', async () => {
    midiTrack();
    book = { stars: ['factory.instrument1'], sounds: [] };
    useBrowser.setState({
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
        cursor: 1,
      },
      devices: [...SHELF],
    });
    render(<Browser />);
    await settle();

    expect(keys()).toEqual([]);
    expectIcon('plugin-preview-factory.instrument0', 'Hear it');
    expectToggle('browser-star-factory.instrument0', 'Star Instrument 0', false);
    expectToggle('browser-star-factory.instrument1', 'Remove the star from Instrument 1', true);
    expectIcon('browser-pack-factory.instrument0', 'Add a one-shot of Instrument 0 to the pack');
    const add = expectIcon('plugin-add-factory.instrument0', 'Add');
    expect(add).toBeEnabled();

    // ⛔ The row's line of plain English, on the kit's tooltip.
    expect(screen.getByTestId('browser-device-factory.instrument0')).toHaveAttribute(
      'data-tip',
      'A keys instrument',
    );
    expect(nativeTitles(screen.getByTestId('browser'))).toEqual([]);
  });

  it('⛔ with no track, Add is a disabled icon whose tooltip says why', async () => {
    useBrowser.setState({
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
        cursor: 1,
      },
      devices: [...SHELF],
    });
    render(<Browser />);
    await settle();
    const add = expectIcon('plugin-add-factory.instrument0', 'Add');
    expect(add).toBeDisabled();
    expect(add).toHaveAttribute('data-tip', 'Add — Select a track first.');
  });

  it('⛔ the pitch-mod pills are one segmented switch, the families and parts multi-select dropdowns, Clear an icon', async () => {
    useBrowser.setState({
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
        cursor: 1,
      },
      devices: [...SHELF],
    });
    render(<Browser />);
    await settle();

    // ⛔ One of three short choices: a segmented switch, Any chosen to begin with.
    const pills = within(screen.getByTestId('browser-pitchmod-pills'));
    const group = pills.getByRole('radiogroup', { name: 'Pitch mod' });
    expect(
      within(group)
        .getAllByRole('radio')
        .map((radio) => radio.dataset['testid']),
    ).toEqual(['browser-pitchmod-any', 'browser-pitchmod-with', 'browser-pitchmod-without']);
    expect(screen.getByTestId('browser-pitchmod-any')).toHaveAttribute('aria-checked', 'true');

    // ⛔ Several of many: two multi-select dropdowns, each named by its axis.
    for (const [id, name] of [
      ['tag-filter-families', 'Family'],
      ['tag-filter-roles', 'Part'],
    ] as const) {
      const field = screen.getByTestId(id);
      expect(field, id).toHaveClass('wavelyne-kit-selwin');
      expect(field, id).toHaveAttribute('aria-haspopup', 'listbox');
      expect(field, id).toHaveAttribute('data-multi', 'true');
      expect(field, id).toHaveAccessibleName(new RegExp(`^${name}`));
    }
    expect(document.querySelectorAll('.wavelyne-browser-pill')).toHaveLength(0);

    // ⛔ Clear: an icon, drawn only while there is something to clear.
    expect(screen.queryByTestId('tag-filter-clear')).toBeNull();
    kitPick('tag-filter-families', 'Keys');
    expectIcon('tag-filter-clear', 'Clear filters');
  });

  it('⛔ Plugins: each row’s Add an icon, and no rendered key', async () => {
    usePlugins.setState({ state: PLUGINS, loaded: true });
    served = [SURGE_ROW];
    useBrowser.setState({
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'plugins' }],
        cursor: 1,
      },
      devices: [SURGE_ROW],
    });
    render(<Browser />);
    await settle();

    expect(keys()).toEqual([]);
    expectIcon(`plugin-add-${SURGE}`, 'Add');
  });

  it('⛔ Chains: each chain’s Load an icon, and no rendered key', async () => {
    midiTrack();
    useBrowser.setState({
      history: { entries: [{ kind: 'categories' }, { kind: 'place', place: 'chains' }], cursor: 1 },
      devices: [],
    });
    render(<Browser />);
    await settle();

    expect(keys()).toEqual([]);
    expectIcon('chain-load-overdriven-guitar', 'Load');
    expect(screen.getByTestId('chain-overdriven-guitar')).toHaveAttribute(
      'data-tip',
      'Electric Guitar › Wavelyne Guitar Amp',
    );
    expect(nativeTitles(screen.getByTestId('browser'))).toEqual([]);
  });

  it('⛔ My Sounds: ONE rendered key, Save sound; each sound’s Remove and Add are icons', async () => {
    midiTrack();
    book = { stars: [], sounds: [SOUND] };
    useBrowser.setState({
      history: { entries: [{ kind: 'categories' }, { kind: 'place', place: 'sounds' }], cursor: 1 },
      devices: [],
    });
    render(<Browser />);
    await settle();

    expect(keys()).toEqual(['sound-save']);
    expect(screen.getByTestId('sound-save')).toHaveAttribute('data-primary', 'true');
    expectIcon('sound-remove-s1', 'Remove Warm Cello from My Sounds');
    expectIcon('sound-add-s1', 'Add');
    expect(screen.getByTestId('sound-s1')).toHaveAttribute('data-tip', 'Cello');
    expect(nativeTitles(screen.getByTestId('browser'))).toEqual([]);
  });

  it('⛔ a folder of files: no rendered key, each path on the kit’s tooltip', async () => {
    useBrowser.setState({
      history: { entries: [{ kind: 'categories' }, { kind: 'folder', path: ORCHID }], cursor: 1 },
      listing: {
        path: ORCHID,
        parent: null,
        entries: [{ name: 'kick.wav', path: `${ORCHID}\\kick.wav`, kind: 'audio' }],
        hasRoot: true,
      },
    });
    render(<Browser />);
    await settle();

    expect(keys()).toEqual([]);
    expect(screen.getByTestId('browser-file')).toHaveAttribute('data-tip', `${ORCHID}\\kick.wav`);
    expect(nativeTitles(screen.getByTestId('browser'))).toEqual([]);
    // ⛔ Back is enabled here, and named as the walkthrough finds it.
    expect(expectIcon('explorer-back', 'Back')).toBeEnabled();
  });

  it('⛔ a folder with a parent: Up one folder sits before the list, never in it (axe)', async () => {
    useBrowser.setState({
      history: { entries: [{ kind: 'categories' }, { kind: 'folder', path: ORCHID }], cursor: 1 },
      listing: {
        path: ORCHID,
        parent: 'C:\\',
        entries: [{ name: 'kick.wav', path: `${ORCHID}\\kick.wav`, kind: 'audio' }],
        hasRoot: true,
      },
    });
    render(<Browser />);
    await settle();

    const up = screen.getByTestId('browser-up');
    const list = screen.getByTestId('browser-files');
    // ⚠ A listbox holds its options and nothing else (`aria-required-children`).
    expect(list.contains(up)).toBe(false);
    expect(within(list).getAllByRole('option')).toHaveLength(1);
    expect(await violations()).toEqual([]);
  });
});

describe('PACK (TASK-437I)', () => {
  it('⛔ ONE rendered key, Export; each slot’s Swap and Remove are icons', () => {
    act(() => {
      useBrowser.setState({
        history: {
          entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
          cursor: 1,
        },
        devices: [...SHELF],
      });
    });
    pack = {
      slots: [
        { typeId: 'factory.instrument0', name: 'Keys 01', instrument: 'Instrument 0', seconds: 1 },
      ],
      max: 25,
    };
    act(() => {
      usePack.setState({ view: pack });
    });
    render(<PackRack />);

    expect(keys()).toEqual(['pack-export']);
    expect(screen.getByTestId('pack-export')).toHaveAttribute('data-primary', 'true');
    expectIcon('pack-swap-0', 'Swap Keys 01 for another take');
    expectIcon('pack-remove-0', 'Remove Keys 01 from the pack');
    expect(screen.getByTestId('pack-play-0')).toHaveAttribute('data-tip', 'Instrument 0');
    expect(nativeTitles(screen.getByTestId('pack'))).toEqual([]);
  });
});

describe('the preview player (TASK-437I)', () => {
  beforeEach(() => {
    usePreview.setState({
      state: {
        playing: false,
        looping: false,
        reverse: false,
        position: 0,
        frames: 96_000,
        sampleRate: 48_000,
        generation: 1,
      },
      shape: { low: [-0.5, -0.5], high: [0.5, 0.5], rms: [], seconds: 2 },
      loaded: { label: 'kick.wav', kind: 'file' },
      refusal: null,
    });
  });

  it('⛔ no rendered key: Play and Stop icons, the direction a segmented switch, Loop an icon toggle', () => {
    render(<PreviewPlayer />);

    expect(keys()).toEqual([]);
    expect(
      expectIcon('preview-playstop', 'Play').querySelector('[data-glyph="play"]'),
    ).not.toBeNull();
    expectIcon('preview-stop', 'Stop');
    expectToggle('preview-loop', 'Loop', false);

    const direction = screen.getByRole('radiogroup', { name: 'Direction' });
    expect(
      within(direction)
        .getAllByRole('radio')
        .map((radio) => radio.dataset['testid']),
    ).toEqual(['preview-reverse', 'preview-forward']);
    expect(screen.getByTestId('preview-reverse')).toHaveAccessibleName('Play backwards');
    expect(screen.getByTestId('preview-forward')).toHaveAccessibleName('Play forwards');
    expect(screen.getByTestId('preview-forward')).toHaveAttribute('aria-checked', 'true');
    expect(nativeTitles(screen.getByTestId('preview-player'))).toEqual([]);
  });

  it('⛔ playing, the one control says Pause and draws the pause bars', () => {
    act(() => {
      usePreview.setState((store) => ({ state: { ...store.state, playing: true } }));
    });
    render(<PreviewPlayer />);
    expect(
      expectIcon('preview-playstop', 'Pause').querySelector('[data-glyph="pause"]'),
    ).not.toBeNull();
  });

  it('⛔ pressing the chosen direction again plays that way again, as the old arrow did', async () => {
    render(<PreviewPlayer />);
    fireEvent.click(screen.getByTestId('preview-forward'));
    await settle();
    expect(callBackend).toHaveBeenCalledWith('preview_set_reverse', { reverse: false });
    expect(callBackend).toHaveBeenCalledWith('preview_play', {});
  });

  it('⛔ the time is a display window: tabular figures in the display ink', () => {
    render(<PreviewPlayer />);
    expect(screen.getByTestId('preview-time')).toHaveClass('wavelyne-preview-time');
    expect(screen.getByTestId('preview-time').closest('.wavelyne-preview-display')).not.toBeNull();
  });
});

describe('the explorer’s header (TASK-437I)', () => {
  it('⛔ Rescan is an icon, and its tooltip says why it is refused while a scan runs', async () => {
    usePlugins.setState({
      state: { ...PLUGINS, scanning: { done: 0, total: 1, current: 'x.clap' } },
      loaded: true,
    });
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'plugins_state'
          ? { ...PLUGINS, scanning: { done: 0, total: 1, current: 'x.clap' } }
          : answer(command),
      ),
    );
    render(<ExplorerPanel />);
    await settle();

    const rescan = expectIcon('plugins-rescan', 'Rescan');
    expect(rescan).toBeDisabled();
    expect(rescan).toHaveAttribute('data-tip', 'Rescan — A scan is already running.');
  });

  it('⛔ a blocked plugin’s Try again is a text button', async () => {
    const blocked: PluginsState = {
      ...PLUGINS,
      index: {
        plugins: [],
        blocked: [{ path: 'D:/Plugins/Bad.vst3', failures: 2, reason: 'it did not answer' }],
      },
    };
    usePlugins.setState({ state: blocked, loaded: true });
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'plugins_state' ? blocked : answer(command)),
    );
    render(<ExplorerPanel />);
    await settle();

    expectTextButton('plugin-unblock-D:/Plugins/Bad.vst3', 'Try again');
    expect(nativeTitles(screen.getByTestId('plugins-tab'))).toEqual([]);
    // ⛔ The explorer itself, past its two agents' panels: the home screen's one key.
    expect(keys(screen.getByTestId('plugins-tab'))).toEqual(['browser-add-folder']);
  });
});

/**
 * ⛔⛔ **NO EXCEPTION** — the instrument list and My Sounds were listboxes whose rows carried their
 * actions beside the option, so the listbox owned buttons (`aria-required-children`), and this file
 * named those two nodes as the one finding allowed. They are ARIA grids now (rows of cells, each
 * action its own cell — `devicewalk.test.tsx`, `soundswalk.test.tsx`), and axe gates them like
 * everything else: any violation anywhere fails.
 */
describe('⛔ the instrument list and My Sounds are grids, gated by axe with no exception', () => {
  it('a shelf: grid › row › gridcell, each action its own cell, the shelf one tab stop', async () => {
    midiTrack();
    useBrowser.setState({
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
        cursor: 1,
      },
      devices: [...SHELF],
    });
    render(<Browser />);
    await settle();

    const grid = screen.getByRole('grid', { name: 'Instruments' });
    expect(grid).toBe(screen.getByTestId('browser-devices'));
    const rows = within(grid).getAllByRole('row');
    expect(rows.map((row) => row.getAttribute('aria-label'))).toEqual([
      'Instrument 0',
      'Instrument 1',
    ]);
    for (const row of rows) {
      for (const button of within(row).getAllByRole('button')) {
        expect(button.parentElement, button.dataset['testid']).toHaveAttribute('role', 'gridcell');
      }
    }
    expect(grid.querySelectorAll('[tabindex="0"]')).toHaveLength(1);
    expect(grid.querySelector('[role="group"]')).toBeNull();
  });

  it('My Sounds: grid › row › gridcell, one tab stop', async () => {
    midiTrack();
    book = { stars: [], sounds: [SOUND] };
    useBrowser.setState({
      history: { entries: [{ kind: 'categories' }, { kind: 'place', place: 'sounds' }], cursor: 1 },
      devices: [],
    });
    render(<Browser />);
    await settle();

    const grid = screen.getByRole('grid', { name: 'My Sounds' });
    expect(grid).toBe(screen.getByTestId('sounds-list'));
    const [row] = within(grid).getAllByRole('row');
    expect(row).toHaveAccessibleName('Warm Cello');
    expect(
      within(row as HTMLElement)
        .getAllByRole('gridcell')
        .map((cell) => cell.getAttribute('aria-colindex')),
    ).toEqual(['1', '2', '3']);
    expect(grid.querySelectorAll('[tabindex="0"]')).toHaveLength(1);
  });
});

describe.each(['dark', 'light'] as const)(
  '⛔ axe over the laid-out explorer — %s theme',
  (theme) => {
    beforeEach(() => {
      document.documentElement.dataset.theme = theme;
      usePlugins.setState({ state: PLUGINS, loaded: true });
      usePreview.setState({
        shape: { low: [-0.5, -0.5], high: [0.5, 0.5], rms: [], seconds: 2 },
        loaded: { label: 'kick.wav', kind: 'file' },
      });
    });

    it('the home screen, the player under it', async () => {
      render(<ExplorerPanel />);
      await settle();
      expect(await violations()).toEqual([]);
    });

    it('a shelf of instruments, its filters and PACK', async () => {
      midiTrack();
      pack = {
        slots: [
          {
            typeId: 'factory.instrument0',
            name: 'Keys 01',
            instrument: 'Instrument 0',
            seconds: 1,
          },
        ],
        max: 25,
      };
      useBrowser.setState({
        history: {
          entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
          cursor: 1,
        },
        devices: [...SHELF],
      });
      render(<ExplorerPanel />);
      await settle();
      expect(await violations()).toEqual([]);
    });

    it('My Sounds', async () => {
      midiTrack();
      book = { stars: [], sounds: [SOUND] };
      useBrowser.setState({
        history: {
          entries: [{ kind: 'categories' }, { kind: 'place', place: 'sounds' }],
          cursor: 1,
        },
        devices: [],
      });
      render(<ExplorerPanel />);
      await settle();
      expect(await violations()).toEqual([]);
    });
  },
);
