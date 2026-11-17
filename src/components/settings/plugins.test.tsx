/**
 * ⛔ **Where a scan looks, and what it found** — TASK-070 and TASK-070A.
 *
 * ⚠ Every claim below is one of the owner's rules made visible, and each one is
 * something a plausible implementation gets wrong:
 *
 *  - A standard folder can be switched off and **not removed**, and it stays in
 *    the list either way — because the list is also documentation of what the
 *    specification says.
 *  - Five user folders, **said out loud**: the sixth is refused by a disabled
 *    control whose tooltip carries the reason (§ F-34).
 *  - A folder that is not there right now is shown as missing and **kept** — an
 *    unplugged drive is plugged in again tomorrow.
 *  - A blocked plugin is **shown**, with what happened and a way back.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PluginsState } from '../../bindings/PluginsState';
import { resetBrowserForTest } from '../../state/browser';
import { resetPreviewForTest } from '../../state/preview';
import { resetPluginsForTest, usePlugins } from '../../state/plugins';
import { applySettings, useSettingsDraft } from '../../state/settingsDraft';
import { useMixer } from '../../state/seam';
import { ExplorerPanel } from '../explorer/ExplorerPanel';

import { PluginsSection } from './PluginsSection';

/**
 * ⛔ **What `browser_place` answers**, set per test.
 *
 * ⚠ Wavelyne's own devices reach the browser through this now, not through the
 * scan index — they have their own places. A test about finding `Wavelyne Compressor` by the
 * word *compressor* has to go where that list is.
 */
let placeRows: unknown = [];

/**
 * ⛔⛔ **WHAT `browser_place` ANSWERS FOR *Plugins* — KEPT IN STEP WITH THE
 * STORE BY [`show`].**
 *
 * ▶ **The browser lists what the BACKEND returns**, and these four tests were
 * green for a while against a list the component built for itself out of the
 * plugins store. `browser_place` was being called for this place and its answer
 * thrown away, so a filter on the backend's list changed nothing on screen and
 * no gate could tell. Answering it here from the same fixture is what makes the
 * mock resemble the product.
 */
let scannedRows: unknown = [];

/** ⛔ **What `preview_browse` answers**, set per test. */
let folderListing: unknown = { path: '', parent: null, entries: [], hasRoot: false };

const { callBackend, hasBackend, theDefaultBackend } = vi.hoisted(() => {
  const theDefaultBackend = (command: string, _args?: Record<string, unknown>) => {
    // ⛔ **The browser's home screen has to come back**, or there is no *Plugins*
    // row to click and every test below selects nothing — which is the shape a
    // gate takes when it silently stops checking. The four places are what
    // `wavelyne_app::preview::home` answers.
    if (command === 'preview_browse') {
      return Promise.resolve(folderListing);
    }
    if (command === 'browser_place') {
      // ⚠ The real `browser_place` branches on the place too — `plugin_rows`
      // for *Plugins*, `devices_in` for Wavelyne's own.
      return Promise.resolve(_args?.['place'] === 'plugins' ? scannedRows : placeRows);
    }
    if (command === 'browser_home') {
      return Promise.resolve({
        places: [
          { place: 'instruments', labelKey: 'places.instruments', count: 11, needsNotes: true },
          { place: 'audioEffects', labelKey: 'places.audioEffects', count: 42, needsNotes: false },
          { place: 'midiEffects', labelKey: 'places.midiEffects', count: 16, needsNotes: true },
          { place: 'plugins', labelKey: 'places.plugins', count: 0, needsNotes: false },
        ],
        roots: [],
      } as unknown);
    }
    return Promise.resolve(undefined as unknown);
  };
  return {
    theDefaultBackend,
    callBackend: vi.fn(theDefaultBackend),
    hasBackend: vi.fn(() => true),
  };
});

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then((value) => ({ value })),
  hasBackend,
}));

const TRACK = '11111111-1111-4111-8111-111111111111';
const STANDARD = 'C:/Program Files/Common Files/VST3';
const MINE = 'D:/Plugins';

function state(extra: Partial<PluginsState> = {}): PluginsState {
  return {
    folders: [
      {
        path: STANDARD,
        format: 'vst3',
        source: 'standard',
        enabled: true,
        missing: false,
      },
      { path: MINE, format: null, source: 'user', enabled: true, missing: false },
    ],
    foldersRemaining: 4,
    index: { plugins: [], blocked: [] },
    scanning: null,
    ...extra,
  };
}

function show(value: PluginsState): void {
  usePlugins.setState({ state: value, loaded: true, problem: undefined });
  // ⚠ **And the browser's answer with it.** `wavelyne_app::preview::plugin_rows`
  // is what this mirrors: the stock format is dropped, and the row carries the
  // uid the host loads by.
  scannedRows = value.index.plugins
    .filter((plugin) => plugin.descriptor.format !== 'stock')
    .map((plugin) => ({
      typeId: plugin.descriptor.identity.uid,
      name: plugin.descriptor.identity.name,
      whatItIs: `${plugin.descriptor.identity.vendor} · ${plugin.descriptor.format}`,
      canHear: false,
      needsSample: false,
      pitchMod: false,
      family: '',
      roles: [],
    }));
}

describe('where a scan looks', () => {
  beforeEach(() => {
    // ⛔⛔ **`mockClear` CLEARS THE CALLS, NOT THE IMPLEMENTATION.**
    //
    // ⚠ A test that installs its own `mockImplementation` keeps it for every
    // test after it in the file, and the next one fails looking for a row that
    // never rendered — for a reason that has nothing to do with what it checks.
    // This is the `resetBrowserForTest` lesson again, one layer down.
    callBackend.mockReset();
    callBackend.mockImplementation(theDefaultBackend);
    resetPluginsForTest();
    useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
    // ⚠ The browser is a module singleton; without this the second test
    // in this file starts wherever the first one navigated to.
    resetBrowserForTest();
    resetPreviewForTest();
    placeRows = [];
    scannedRows = [];
    folderListing = { path: '', parent: null, entries: [], hasRoot: false };
  });

  it('lists the standard folders as the folders they are', () => {
    // ⛔ Not as the word "default": the list is also documentation of what the
    // specification says.
    show(state());
    render(<PluginsSection />);
    expect(screen.getByTestId(`plugin-path-${STANDARD}`).textContent).toContain(STANDARD);
  });

  it('⛔ a standard folder can be switched off and cannot be removed', async () => {
    show(state());
    render(<PluginsSection />);

    // There is no Remove beside it — only beside the user's own.
    expect(screen.queryByTestId(`plugin-path-remove-${STANDARD}`)).toBeNull();
    expect(screen.getByTestId(`plugin-path-remove-${MINE}`)).toBeInTheDocument();

    fireEvent.click(screen.getAllByRole('checkbox')[0] as HTMLElement);
    // ⚠ Staged, written by Apply (2026-11-17: Settings saves nothing until Apply or OK).
    await act(() => applySettings());
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('plugins_set_folder_enabled', {
        path: STANDARD,
        enabled: false,
      });
    });
  });

  it('⚠ a user folder is removed rather than disabled — two ways to say it is one too many', () => {
    show(state());
    render(<PluginsSection />);
    const boxes = screen.getAllByRole('checkbox');
    expect(boxes[1]).toBeDisabled();
  });

  it('⛔ five is the limit, and the disabled button says why', () => {
    // § F-34: a disabled control explains itself, and the reason is the real
    // one — a scan starts a process per plugin.
    show(state({ foldersRemaining: 0 }));
    render(<PluginsSection />);
    const add = screen.getByTestId('plugin-path-add');
    expect(add).toBeDisabled();
    // ⛔ THE LAYOUT PASS (TASK-437I): a small icon now, so the reason is its
    // tooltip (the kit's `data-tip`), not a `title`.
    expect((add.getAttribute('data-tip') ?? '').toLowerCase()).toContain('five');
  });

  it('says how many of your own folders are left', () => {
    show(state({ foldersRemaining: 2 }));
    render(<PluginsSection />);
    expect(screen.getByTestId('plugin-path-remaining').textContent).toContain('2');
  });

  it('⚠ a folder that is not there is shown as missing and stays in the list', () => {
    show(
      state({
        folders: [{ path: MINE, format: null, source: 'user', enabled: true, missing: true }],
        foldersRemaining: 4,
      }),
    );
    render(<PluginsSection />);
    const row = screen.getByTestId(`plugin-path-${MINE}`);
    expect(row).toHaveAttribute('data-missing', 'true');
    expect(row.textContent).toContain(MINE);
  });

  it('asks Rust for the picker rather than typing a path', async () => {
    // ⛔ The operating system's own folder picker, from inside a command — so
    // it costs no capability. See `plugins_pick_folder`: it chooses, and the add
    // waits for Settings' Apply (2026-11-17).
    show(state());
    render(<PluginsSection />);
    fireEvent.click(screen.getByTestId('plugin-path-add'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('plugins_pick_folder');
    });
  });
});

describe('the plugins tab', () => {
  beforeEach(() => {
    callBackend.mockReset();
    callBackend.mockImplementation(theDefaultBackend);
    resetPluginsForTest();
    // ⚠ The browser is a module singleton; without this the second test
    // in this file starts wherever the first one navigated to.
    resetBrowserForTest();
    resetPreviewForTest();
    useMixer.setState({ selected: null });
  });

  /**
   * ⛔ **The plugin list lives inside the browser's *Plugins* place now.**
   *
   * ▶ Owner instruction: the File Explorer is *"just like Ableton's browser"* —
   * a home screen of places you navigate into, not one flat list. So a test
   * about the plugin list has to go where the list is, exactly as a producer
   * does. ⚠ That is a real part of the behaviour, not test scaffolding: a panel
   * that showed the list without the click would not be the panel that shipped.
   */
  async function openPlugins(): Promise<void> {
    fireEvent.click(await screen.findByTestId('browser-place-plugins'));
  }

  /**
   * ⛔⛔ **AN AUDIO LANE IS TOLD IT CANNOT USE MIDI EFFECTS.**
   *
   * ▶ Owner, 2026-09-04: *"if you click on MIDI Effects when you have an Audio
   * track selected, then it should say so somewhere"* — and explicitly not by
   * emptying the list.
   */
  it('⛔ says so when the selected lane cannot use the category, and does not empty it', async () => {
    useMixer.setState({
      selected: TRACK,
      strips: [{ trackId: TRACK, kind: 'audio' } as never],
    });
    placeRows = [
      {
        typeId: 'arp',
        name: 'Arpeggiator',
        whatItIs: '',
        canHear: false,
        needsSample: false,
        pitchMod: false,
        family: '',
        roles: [],
      },
    ];
    show(state());
    render(<ExplorerPanel />);
    fireEvent.click(await screen.findByTestId('browser-place-midiEffects'));
    expect(await screen.findByTestId('browser-wrong-lane')).toBeInTheDocument();
    // ⛔ **And the device is still listed.** Hiding Wavelyne's own is the thing the
    // owner ruled out; the notice is the whole of the change.
    expect(await screen.findByTestId('browser-devices')).toHaveTextContent('Arpeggiator');
  });

  /** ⚠ **And a MIDI lane is told nothing**, because there is nothing to say. */
  it('says nothing when the lane fits the category', async () => {
    useMixer.setState({
      selected: TRACK,
      strips: [{ trackId: TRACK, kind: 'midi' } as never],
    });
    show(state());
    render(<ExplorerPanel />);
    fireEvent.click(await screen.findByTestId('browser-place-midiEffects'));
    await screen.findByTestId('browser-devices');
    expect(screen.queryByTestId('browser-wrong-lane')).toBeNull();
  });

  /**
   * ⛔⛔ **CHANGING LANE RE-READS THE LIST.**
   *
   * ▶ Owner: *"it just depends on which lane is selected"*. The backend does the
   * filtering, so without this re-read a producer moving from an audio track to
   * a MIDI one keeps looking at the audio track's shorter list.
   */
  it('⛔ re-reads the place when the selected lane changes', async () => {
    useMixer.setState({
      selected: TRACK,
      strips: [{ trackId: TRACK, kind: 'audio' } as never],
    });
    show(state());
    render(<ExplorerPanel />);
    await openPlugins();
    const before = callBackend.mock.calls.filter(([command]) => command === 'browser_place').length;

    await act(async () => {
      useMixer.setState({ strips: [{ trackId: TRACK, kind: 'midi' } as never] });
      await Promise.resolve();
    });

    await waitFor(() => {
      const after = callBackend.mock.calls.filter(
        ([command]) => command === 'browser_place',
      ).length;
      expect(after).toBeGreaterThan(before);
    });
    // ⚠ **And it sent the NEW lane**, not the one it was mounted with.
    const last = callBackend.mock.calls.filter(([command]) => command === 'browser_place').at(-1);
    expect((last?.[1] as { lane?: unknown } | undefined)?.lane).toBe('midi');
  });

  /**
   * ⛔⛔ **A PLUGIN FOUND MID-SCAN APPEARS WITHOUT NAVIGATING AWAY.**
   *
   * ▶ Owner: *"the plugins should load into the list as they're found not all
   * after"*. The scanner streaming into the store is only half of that — the
   * list draws whichever plugins `browser_place` returned, and that is fetched
   * on navigation. **Nothing re-fetched it while a scan ran**, so a streamed
   * plugin sat in the store, undrawn, until the producer navigated.
   *
   * ⚠ **No gate could see it**, because every other test in this file seeds the
   * store *before* rendering. This one changes the store while the list is on
   * screen, which is what a scan actually does.
   */
  it('⛔ draws a plugin that arrives while the list is already open', async () => {
    const plugin = (uid: string, name: string) => ({
      descriptor: {
        identity: { uid, name, vendor: 'Soundlab', version: '1' },
        format: 'vst3' as const,
        path: `D:/Plugins/${name}.vst3`,
        domain: 'audio' as const,
        hasEditor: true,
        whatItIs: '',
      },
      key: { path: `D:/Plugins/${name}.vst3`, modified: 1, size: 1 },
    });

    show(state({ index: { plugins: [plugin('a', 'Alpha')], blocked: [] } }));
    render(<ExplorerPanel />);
    await openPlugins();
    expect(await screen.findByTestId('plugin-a')).toBeInTheDocument();

    // ⚠ The scan finds a second one — the store changes under a list that is
    // already on screen, exactly as a poll mid-walk does.
    await act(async () => {
      show(
        state({
          index: { plugins: [plugin('a', 'Alpha'), plugin('b', 'Beta')], blocked: [] },
        }),
      );
      await Promise.resolve();
    });

    expect(await screen.findByTestId('plugin-b')).toBeInTheDocument();
    expect(screen.getByTestId('plugin-a')).toBeInTheDocument();
  });

  /**
   * ⛔⛔ **THE ROW SHOWS THE NAME THE BACKEND SENT, NOT THE RAW DESCRIPTOR.**
   *
   * ▶ `plugin_rows` sets `name` to `PluginIdentity::display_name()`, which
   * collapses `Soundlab 8BIT/1 - Soundlab 8BIT` to `Soundlab 8BIT`. The browser
   * rendered `plugin.descriptor.identity.name` instead, so the row showed the
   * doubled name while the window that opened from it showed the collapsed one
   * — exactly the *"cannot match the window to the row"* symptom the collapse
   * was added to remove.
   *
   * ⚠ **The rule itself is NOT re-implemented here.** This overrides the
   * backend's answer with a value that is deliberately unlike the descriptor's,
   * so the only way to pass is to render what the backend said. The rule has
   * five gates of its own in `wavelyne-project`.
   */
  it('⛔ draws the name the backend sent, not the raw descriptor name', async () => {
    show(
      state({
        index: {
          plugins: [
            {
              descriptor: {
                identity: {
                  uid: 'com.soundlab.8bit',
                  name: 'Soundlab 8BIT/1 - Soundlab 8BIT',
                  vendor: 'Soundlab',
                  version: '1',
                },
                format: 'vst3' as const,
                path: 'D:/Plugins/8BIT.vst3',
                domain: 'audio' as const,
                hasEditor: true,
                whatItIs: '',
              },
              key: { path: 'D:/Plugins/8BIT.vst3', modified: 1, size: 1 },
            },
          ],
          blocked: [],
        },
      }),
    );
    // ⚠ After `show`, because `show` fills this from the fixture.
    scannedRows = [
      {
        typeId: 'com.soundlab.8bit',
        name: 'Soundlab 8BIT',
        whatItIs: 'Soundlab · vst3',
        canHear: false,
        needsSample: false,
        pitchMod: false,
        family: '',
        roles: [],
      },
    ];

    render(<ExplorerPanel />);
    await openPlugins();
    const row = await screen.findByTestId('plugin-com.soundlab.8bit');
    expect(row).toHaveTextContent('Soundlab 8BIT');
    expect(row.textContent ?? '').not.toContain('/1 - ');
  });

  it('is honest when nothing has been found yet', async () => {
    show(state());
    render(<ExplorerPanel />);
    await openPlugins();
    expect(await screen.findByTestId('plugins-none')).toBeInTheDocument();
  });

  it('⛔ says which file a running scan is looking at, by name', () => {
    // The one a producer needs to see is the one that is about to hang.
    show(state({ scanning: { done: 3, total: 40, current: 'Surge XT.clap' } }));
    render(<ExplorerPanel />);
    const progress = screen.getByTestId('plugins-progress').textContent ?? '';
    expect(progress).toContain('Surge XT.clap');
    expect(progress).toContain('3');
    expect(progress).toContain('40');
  });

  it('⚠ Rescan is refused while one is running, and says so', () => {
    show(state({ scanning: { done: 0, total: 1, current: 'x.clap' } }));
    render(<ExplorerPanel />);
    const rescan = screen.getByTestId('plugins-rescan');
    expect(rescan).toBeDisabled();
    // ⚠ On the kit's tooltip (TASK-437I): its name, and why.
    expect(rescan.getAttribute('data-tip') ?? '').toContain('already running');
  });

  it('⛔ shows a blocked plugin with what happened and a way back', () => {
    // A quarantine nobody can see is a plugin that silently vanished from a
    // producer's collection.
    show(
      state({
        index: {
          plugins: [],
          blocked: [
            { path: 'D:/Plugins/Bad.vst3', failures: 2, reason: 'the plugin did not answer' },
          ],
        },
      }),
    );
    render(<ExplorerPanel />);
    const blocked = screen.getByTestId('plugins-blocked').textContent ?? '';
    expect(blocked).toContain('Bad.vst3');
    expect(blocked).toContain('did not answer');
    expect(screen.getByTestId('plugin-unblock-D:/Plugins/Bad.vst3')).toBeInTheDocument();
  });

  it('⚠ cannot add a plugin with no track selected, and says why', async () => {
    show(
      state({
        index: {
          plugins: [
            {
              descriptor: {
                identity: {
                  uid: 'org.surge.xt',
                  name: 'Surge XT',
                  vendor: 'Surge Synth Team',
                  version: '1.3',
                },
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
      }),
    );
    render(<ExplorerPanel />);
    await openPlugins();
    const add = await screen.findByTestId('plugin-add-org.surge.xt');
    expect(add).toBeDisabled();
    expect(add.getAttribute('data-tip') ?? '').toContain('Select a track first');
  });

  it('adds a plugin onto the end of the selected track’s chain', async () => {
    useMixer.setState({ selected: TRACK });
    show(
      state({
        index: {
          plugins: [
            {
              descriptor: {
                identity: {
                  uid: 'org.surge.xt',
                  name: 'Surge XT',
                  vendor: 'Surge Synth Team',
                  version: '1.3',
                },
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
      }),
    );
    render(<ExplorerPanel />);
    await openPlugins();
    fireEvent.click(await screen.findByTestId('plugin-add-org.surge.xt'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('device_add', {
        track: TRACK,
        uid: 'org.surge.xt',
        at: 0,
      });
    });
  });

  it('filters by name and by maker', async () => {
    const plugin = (uid: string, name: string, vendor: string) => ({
      descriptor: {
        identity: { uid, name, vendor, version: '1' },
        format: 'clap' as const,
        path: `D:/Plugins/${name}.clap`,
        domain: 'audio' as const,
        hasEditor: true,
        // ⚠ Empty, as it is for every hosted plugin — a VST 3 or a CLAP tells a
        // host its name and nothing about what it does.
        whatItIs: '',
      },
      key: { path: `D:/Plugins/${name}.clap`, modified: 1, size: 1 },
    });
    show(
      state({
        index: {
          plugins: [plugin('a', 'Reverb', 'Valhalla'), plugin('b', 'Delay', 'Soundtoys')],
          blocked: [],
        },
      }),
    );
    render(<ExplorerPanel />);
    await openPlugins();
    fireEvent.change(screen.getByTestId('plugins-filter'), { target: { value: 'valhalla' } });
    expect(await screen.findByTestId('plugin-a')).toBeInTheDocument();
    expect(screen.queryByTestId('plugin-b')).toBeNull();
  });

  it("⛔ finds one of Wavelyne's own by what it IS, not only by what it is called", async () => {
    // ⛔⛔ § 1: *"the search index over that column is not optional — it is the
    // only thing making an evocative name usable, and shipping the names
    // without it makes the whole set worse than generic ones."* `Wavelyne Compressor` is a
    // compressor and nothing about the word says so.
    //
    // ⚠ **Asked of a PLACE, not of the plugin list.** Wavelyne's own devices reach
    // the browser through `browser_place` now — the scan index carries them for
    // the rack's sake, but the browser draws them from the roster, under
    // *Audio Effects*. The rule is the same; the list moved.
    placeRows = [
      {
        typeId: 'compressor',
        name: 'Wavelyne Compressor',
        whatItIs: 'clean compressor, four modelled circuits',
        canHear: false,
        needsSample: false,
      },
      {
        typeId: 'reverb',
        name: 'Wavelyne Reverb',
        whatItIs: 'the room reverb',
        canHear: false,
        needsSample: false,
      },
    ];
    show(state());
    render(<ExplorerPanel />);
    fireEvent.click(await screen.findByTestId('browser-place-audioEffects'));
    fireEvent.change(screen.getByTestId('plugins-filter'), { target: { value: 'compressor' } });
    expect(await screen.findByTestId('browser-device-compressor')).toBeInTheDocument();
    expect(screen.queryByTestId('browser-device-reverb')).toBeNull();
  });

  it("⛔ keeps Wavelyne's own OUT of Plugins, and labels a real one by its format", async () => {
    // ⛔⛔ **TWO RULES, AND THE SECOND IS WHY THE FIRST MATTERS.**
    //
    // ▶ *Plugins* means somebody else's plugins — Ableton draws the same line.
    // The scan index carries Wavelyne's own seventy-five as well, because that is
    // what made the roster reachable at all; leaving them in this list would
    // show every one of them twice and make *Plugins* the only place anybody
    // needed.
    //
    // ⚠ **And the format is drawn from a record, not a ternary.** A two-branch
    // expression over a three-variant type labelled all seventy-five of Wavelyne's
    // own "CLAP" the moment they reached a list — the defect this test was
    // written for, kept here on the format that still appears.
    show(
      state({
        index: {
          plugins: [
            {
              descriptor: {
                identity: {
                  uid: 'compressor',
                  name: 'Wavelyne Compressor',
                  vendor: 'Wavelyne',
                  version: '0.1.0',
                },
                format: 'stock' as const,
                path: '',
                domain: 'audio' as const,
                hasEditor: false,
                whatItIs: 'clean compressor',
              },
              key: { path: '', modified: 0, size: 0 },
            },
            {
              descriptor: {
                identity: { uid: 'org.surge.xt', name: 'Surge XT', vendor: 'Surge', version: '1' },
                format: 'clap' as const,
                path: 'D:/Plugins/Surge XT.clap',
                domain: 'instrument' as const,
                hasEditor: true,
                whatItIs: '',
              },
              key: { path: 'D:/Plugins/Surge XT.clap', modified: 1, size: 1 },
            },
          ],
          blocked: [],
        },
      }),
    );
    render(<ExplorerPanel />);
    await openPlugins();

    expect(await screen.findByTestId('plugin-org.surge.xt')).toHaveTextContent('CLAP');
    expect(
      screen.queryByTestId('plugin-compressor'),
      "Wavelyne's own device is listed under Plugins, where it would appear twice",
    ).toBeNull();
  });

  it('⛔ says on the ▶ itself whether the device can be heard unaided', async () => {
    // ⛔⛔ **SIX OF THE SEVENTY-FIVE SOUND AS THEY ARE.**
    //
    // ▶ The rest of the instruments are samplers: their ▶ answers *"load a
    // sample into it"*, which is a true answer, so the button stays. ⚠ But a
    // caller that wants a device it can actually *hear* — the walkthrough, which
    // screenshots a waveform — took the first ▶ it found, got `Wavelyne Multisampler`, and
    // pictured the refusal under a caption promising a waveform. The button now
    // says which it is, so that caller can choose.
    placeRows = [
      {
        typeId: 'multisampler',
        name: 'Wavelyne Multisampler',
        whatItIs: 'the sampler',
        canHear: false,
        needsSample: true,
      },
      {
        typeId: 'modelled_synth',
        name: 'Wavelyne Modelled Synth',
        whatItIs: 'the analogue-modelled synth',
        canHear: true,
        needsSample: false,
      },
      {
        typeId: 'compressor',
        name: 'Wavelyne Compressor',
        whatItIs: 'clean compressor',
        canHear: false,
        needsSample: false,
      },
    ];
    show(state());
    render(<ExplorerPanel />);
    fireEvent.click(await screen.findByTestId('browser-place-instruments'));

    expect(await screen.findByTestId('plugin-preview-modelled_synth')).toHaveAttribute(
      'data-can-hear',
      'true',
    );
    expect(screen.getByTestId('plugin-preview-multisampler')).toHaveAttribute(
      'data-can-hear',
      'false',
    );
    expect(
      screen.queryByTestId('plugin-preview-compressor'),
      'a compressor has no voice at all, so a ▶ on it can only ever refuse',
    ).toBeNull();
  });

  it('⛔ filters the samples inside a folder, not only the device lists', async () => {
    // ⛔⛔ **THE OWNER ASKED FOR THIS HALF BY NAME.**
    //
    // ▶ *"you should be able to filter the instruments/samples from the folders
    // you are viewing"* — **from the folders**. A filter that narrows the four
    // device places and then goes inert the moment you open a sample folder is
    // the half that matters least: a place holds tens of rows, a drum library
    // holds thousands.
    //
    // ⚠ The device half was tested and this half was not, which is how a
    // half-wired filter ships looking complete.
    const home = {
      places: [
        { place: 'instruments', labelKey: 'places.instruments', count: 11, needsNotes: true },
      ],
      roots: [{ name: 'Library', path: 'D:/Library' }],
    };
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'browser_home') return Promise.resolve(home as unknown);
      if (command === 'preview_browse') return Promise.resolve(folderListing);
      return Promise.resolve(undefined as unknown);
    });
    folderListing = {
      path: 'D:/Library',
      parent: null,
      hasRoot: true,
      entries: [
        { name: 'Kick 909.wav', path: 'D:/Library/Kick 909.wav', kind: 'audio' as const },
        { name: 'Snare Rim.wav', path: 'D:/Library/Snare Rim.wav', kind: 'audio' as const },
        { name: 'Kicks', path: 'D:/Library/Kicks', kind: 'folder' as const },
      ],
    };
    show(state());
    render(<ExplorerPanel />);
    fireEvent.click(await screen.findByTestId('browser-root'));
    expect(await screen.findAllByTestId(/^browser-(file|folder)$/)).toHaveLength(3);

    fireEvent.change(screen.getByTestId('plugins-filter'), { target: { value: 'kick' } });
    const shown = screen.getAllByTestId(/^browser-(file|folder)$/).map((n) => n.textContent);
    expect(shown).toEqual(['Kick 909.wav', 'Kicks›']);
  });

  it('⛔ → plays the selected instrument forwards and ← plays it backwards', async () => {
    // ⛔⛔ **THE DIRECTION IS SET BEFORE THE PLAY, NOT AFTER.**
    //
    // ▶ Owner instruction: *"left arrow plays the instrument backwards and
    // right arrow plays it forward when you click on it, and you should be able
    // to select the instrument to be able to do that as well"*.
    //
    // ⚠ **Order is the whole defect this guards.** Loading the clip and *then*
    // setting the direction plays the first press forwards and only reverses on
    // the second — which feels like a dropped keypress, not a bug, so nobody
    // reports it.
    placeRows = [
      {
        typeId: 'bowed.0',
        name: 'Violin',
        whatItIs: 'Strings',
        canHear: true,
        needsSample: false,
      },
    ];
    show(state());
    render(<ExplorerPanel />);
    fireEvent.click(await screen.findByTestId('browser-place-instruments'));

    const row = await screen.findByTestId('browser-device-bowed.0');
    fireEvent.click(row);
    // ⚠ The selection is the grid row's (TASK-437I); the name is the cell the keys are heard on.
    expect(row.closest('[role="row"]'), 'clicking a name does not select it').toHaveAttribute(
      'aria-selected',
      'true',
    );

    vi.mocked(callBackend).mockClear();
    fireEvent.keyDown(row, { key: 'ArrowLeft' });
    await waitFor(() => {
      const order = vi.mocked(callBackend).mock.calls.map((c) => c[0]);
      expect(order).toContain('preview_set_reverse');
      expect(order).toContain('preview_device');
      expect(
        order.indexOf('preview_set_reverse'),
        'the clip was loaded before the direction was set, so ← plays forwards once',
      ).toBeLessThan(order.indexOf('preview_device'));
    });
    expect(vi.mocked(callBackend).mock.calls[0]?.[1]).toMatchObject({ reverse: true });

    vi.mocked(callBackend).mockClear();
    fireEvent.keyDown(row, { key: 'ArrowRight' });
    await waitFor(() => {
      expect(vi.mocked(callBackend).mock.calls[0]?.[1]).toMatchObject({ reverse: false });
    });
  });
});
