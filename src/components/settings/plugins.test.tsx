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

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PluginsState } from '../../bindings/PluginsState';
import { resetPluginsForTest, usePlugins } from '../../state/plugins';
import { useMixer } from '../../state/seam';
import { PluginsTab } from '../explorer/PluginsTab';

import { PluginsSection } from './PluginsSection';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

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
}

describe('where a scan looks', () => {
  beforeEach(() => {
    callBackend.mockClear();
    resetPluginsForTest();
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
    expect((add.getAttribute('title') ?? '').toLowerCase()).toContain('five');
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
    // it costs no capability. See `plugins_add_folder`.
    show(state());
    render(<PluginsSection />);
    fireEvent.click(screen.getByTestId('plugin-path-add'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('plugins_add_folder', undefined);
    });
  });
});

describe('the plugins tab', () => {
  beforeEach(() => {
    callBackend.mockClear();
    resetPluginsForTest();
    useMixer.setState({ selected: null });
  });

  it('is honest when nothing has been found yet', () => {
    show(state());
    render(<PluginsTab />);
    expect(screen.getByTestId('plugins-none')).toBeInTheDocument();
  });

  it('⛔ says which file a running scan is looking at, by name', () => {
    // The one a producer needs to see is the one that is about to hang.
    show(state({ scanning: { done: 3, total: 40, current: 'Surge XT.clap' } }));
    render(<PluginsTab />);
    const progress = screen.getByTestId('plugins-progress').textContent ?? '';
    expect(progress).toContain('Surge XT.clap');
    expect(progress).toContain('3');
    expect(progress).toContain('40');
  });

  it('⚠ Rescan is refused while one is running, and says so', () => {
    show(state({ scanning: { done: 0, total: 1, current: 'x.clap' } }));
    render(<PluginsTab />);
    const rescan = screen.getByTestId('plugins-rescan');
    expect(rescan).toBeDisabled();
    expect(rescan.getAttribute('title') ?? '').not.toBe('');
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
    render(<PluginsTab />);
    const blocked = screen.getByTestId('plugins-blocked').textContent ?? '';
    expect(blocked).toContain('Bad.vst3');
    expect(blocked).toContain('did not answer');
    expect(screen.getByTestId('plugin-unblock-D:/Plugins/Bad.vst3')).toBeInTheDocument();
  });

  it('⚠ cannot add a plugin with no track selected, and says why', () => {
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
    render(<PluginsTab />);
    const add = screen.getByTestId('plugin-add-org.surge.xt');
    expect(add).toBeDisabled();
    expect(add.getAttribute('title') ?? '').not.toBe('');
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
    render(<PluginsTab />);
    fireEvent.click(screen.getByTestId('plugin-add-org.surge.xt'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('device_add', {
        track: TRACK,
        uid: 'org.surge.xt',
        at: 0,
      });
    });
  });

  it('filters by name and by maker', () => {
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
    render(<PluginsTab />);
    fireEvent.change(screen.getByTestId('plugins-filter'), { target: { value: 'valhalla' } });
    expect(screen.getByTestId('plugin-a')).toBeInTheDocument();
    expect(screen.queryByTestId('plugin-b')).toBeNull();
  });

  it("⛔ finds one of Ronin's own by what it IS, not only by what it is called", () => {
    // ⛔⛔ § 1: *"the search index over that column is not optional — it is the
    // only thing making an evocative name usable, and shipping the names
    // without it makes the whole set worse than generic ones."* `Vise` is a
    // compressor and nothing about the word says so.
    const stock = (uid: string, name: string, whatItIs: string) => ({
      descriptor: {
        identity: { uid, name, vendor: 'Ronin', version: '0.1.0' },
        format: 'stock' as const,
        path: '',
        domain: 'audio' as const,
        hasEditor: false,
        whatItIs,
      },
      key: { path: '', modified: 0, size: 0 },
    });
    show(
      state({
        index: {
          plugins: [
            stock('vise', 'Vise', 'clean compressor, four modelled circuits'),
            stock('chamber', 'Chamber', 'the room reverb'),
          ],
          blocked: [],
        },
      }),
    );
    render(<PluginsTab />);
    fireEvent.change(screen.getByTestId('plugins-filter'), { target: { value: 'compressor' } });
    expect(screen.getByTestId('plugin-vise')).toBeInTheDocument();
    expect(screen.queryByTestId('plugin-chamber')).toBeNull();
  });

  it("⚠ labels Ronin's own as Ronin rather than as CLAP", () => {
    // ⛔ The badge was `format === 'vst3' ? 'VST3' : 'CLAP'` — a two-branch
    // expression over a three-variant type, which called every one of the
    // seventy-five a CLAP the moment they reached this list.
    show(
      state({
        index: {
          plugins: [
            {
              descriptor: {
                identity: { uid: 'vise', name: 'Vise', vendor: 'Ronin', version: '0.1.0' },
                format: 'stock' as const,
                path: '',
                domain: 'audio' as const,
                hasEditor: false,
                whatItIs: 'clean compressor',
              },
              key: { path: '', modified: 0, size: 0 },
            },
          ],
          blocked: [],
        },
      }),
    );
    render(<PluginsTab />);
    expect(screen.getByTestId('plugin-vise')).toHaveTextContent('Ronin');
    expect(screen.getByTestId('plugin-vise')).not.toHaveTextContent('CLAP');
  });
});
