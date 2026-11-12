/**
 * ⛔⛔ **THE THREE BUNDLED PLUGINS ARE LISTED AS STOCK, WITH AN ADD AND NOTHING
 * ELSE** — TASK-361A.
 *
 * ▶ Owner, 2026-10-27/28: Freally MIDI Master, Flipcopy and Takelight ship in
 * Wavelyne's installer, and Wavelyne lists them in its browser **as stock
 * plugins, with no Generate or Copy keys**: they are plugins a producer puts
 * on a track, and Wavelyne has no generator of its own.
 *
 * ⚠ **Marked by their CLAP id**, the one `crates/wavelyne-host/src/scan.rs`
 * marks them by (`is_bundled`), and drawn with the badge Wavelyne's own
 * devices carry — the mark that says *this ships with the DAW, so it is on
 * every machine a project opens on*. Their VST3s, which a scan also finds,
 * stay VST3s.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { Browser } from './Browser';
import type { DeviceRow } from '../../bindings/DeviceRow';
import type { Home } from '../../bindings/Home';
import type { ScannedPlugin } from '../../bindings/ScannedPlugin';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { BUNDLED_CLAP_IDS, isBundledPlugin } from '../../state/bundledPlugins';
import { resetPreviewForTest } from '../../state/preview';
import { resetAddGuardForTest, usePlugins, useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

const TAKELIGHT = 'com.freallyproducts.takelight';

const HOME: Home = {
  places: [{ place: 'plugins', labelKey: 'places.plugins', count: 3, needsNotes: false }],
  roots: [],
  kits: [],
};

/** One plugin as the scan index holds it. */
function scanned(
  uid: string,
  name: string,
  vendor: string,
  format: 'clap' | 'vst3',
): ScannedPlugin {
  return {
    descriptor: {
      identity: { uid, name, vendor, version: '0.6.1' },
      format,
      path: `C:\\Program Files\\Common Files\\${format.toUpperCase()}\\${name}.${format}`,
      domain: 'audio',
      hasEditor: true,
      whatItIs: '',
    },
    key: { path: '', modified: 0, size: 0 },
  };
}

/** The backend's row for it, which decides which plugins the list draws. */
function row(uid: string, name: string): DeviceRow {
  return {
    typeId: uid,
    name,
    whatItIs: '',
    canHear: true,
    needsSample: false,
    domain: 'audio',
    pitchMod: false,
    family: '',
    roles: [],
  };
}

/** The Plugins place, holding Takelight's CLAP and VST3 and somebody else's CLAP. */
function inPlugins(): void {
  usePlugins.setState({
    loaded: true,
    state: {
      folders: [],
      foldersRemaining: 5,
      scanning: null,
      index: {
        plugins: [
          scanned(TAKELIGHT, 'Freally Takelight', 'Freally', 'clap'),
          scanned('takelight-vst3-class-id', 'Freally Takelight', 'Freally', 'vst3'),
          scanned('org.surge-synth-team.surge-xt', 'Surge XT', 'Surge Synth Team', 'clap'),
        ],
        blocked: [],
      },
    },
  });
  useBrowser.setState({
    home: HOME,
    devices: [
      row(TAKELIGHT, 'Freally Takelight'),
      row('takelight-vst3-class-id', 'Freally Takelight'),
      row('org.surge-synth-team.surge-xt', 'Surge XT'),
    ],
    history: { entries: [{ kind: 'categories' }, { kind: 'place', place: 'plugins' }], cursor: 1 },
  });
  useMixer.setState({ selected: 'track-1' });
  useRack.setState({
    view: {
      track: 'track-1',
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    },
  });
}

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  resetAddGuardForTest();
});

const badgeOf = (uid: string): HTMLElement => {
  const badge = screen.getByTestId(`plugin-${uid}`).querySelector('.wavelyne-device-badge');
  if (!(badge instanceof HTMLElement)) throw new Error(`${uid} has no badge`);
  return badge;
};

describe('⛔⛔ the bundled plugins in the Plugins place', () => {
  it('draws a bundled CLAP with the stock badge Wavelyne’s own devices carry', () => {
    inPlugins();
    render(<Browser />);
    const badge = badgeOf(TAKELIGHT);
    expect(badge.dataset.format).toBe('stock');
    expect(badge.textContent).toBe('Wavelyne');
    expect(screen.getByTestId(`plugin-${TAKELIGHT}`).dataset.bundled).toBe('true');
  });

  it('⚠ leaves its VST3, and somebody else’s plugin, as what they are', () => {
    inPlugins();
    render(<Browser />);
    expect(badgeOf('takelight-vst3-class-id').textContent).toBe('VST3');
    expect(badgeOf('org.surge-synth-team.surge-xt').textContent).toBe('CLAP');
    expect(
      screen.getByTestId('plugin-org.surge-synth-team.surge-xt').dataset.bundled,
    ).toBeUndefined();
  });

  it('⛔⛔ offers Add and nothing else: no Generate key, no Copy key', () => {
    inPlugins();
    render(<Browser />);
    const item = screen.getByTestId(`plugin-${TAKELIGHT}`).closest('li');
    if (item === null) throw new Error('the row is not in a list item');
    const keys = within(item).getAllByRole('button');
    // ⚠ THE LAYOUT PASS (TASK-437I): Add is the kit's named icon, so its name is its label.
    expect(keys.map((key) => key.getAttribute('aria-label'))).toEqual(['Add']);
    expect(within(item).queryByRole('button', { name: /generate|copy/i })).toBeNull();
    expect(keys[0]).not.toBeDisabled();
  });
});

describe('⛔ which plugins are the bundled three', () => {
  it('is their CLAP ids, exactly as bundled-plugins.lock names them', () => {
    const lock = JSON.parse(readFileSync(join(process.cwd(), 'bundled-plugins.lock'), 'utf8')) as {
      plugins: { clap: { id: string } }[];
    };
    expect([...BUNDLED_CLAP_IDS]).toEqual(lock.plugins.map((pin) => pin.clap.id));
  });

  it('marks a CLAP by its id, and never a VST3', () => {
    const takelight = scanned(TAKELIGHT, 'Freally Takelight', 'Freally', 'clap').descriptor;
    expect(isBundledPlugin(takelight)).toBe(true);
    expect(isBundledPlugin({ ...takelight, format: 'vst3' })).toBe(false);
    expect(
      isBundledPlugin({ ...takelight, identity: { ...takelight.identity, uid: 'other' } }),
    ).toBe(false);
  });

  it('⛔ marks only the copy in the system CLAP folder, never another plugin claiming the id', () => {
    // ▶ Review, 2026-10-30 (C-9): the stock badge was given by id alone, so any
    // CLAP on the scan paths declaring Takelight's id was shown as Wavelyne's
    // own, and the walkthrough ringed it as Takelight.
    const takelight = scanned(TAKELIGHT, 'Freally Takelight', 'Freally', 'clap').descriptor;
    expect(isBundledPlugin({ ...takelight, path: 'C:\\Elsewhere\\x.clap' })).toBe(false);
    expect(
      isBundledPlugin({ ...takelight, path: 'C:\\Program Files\\Common Files\\CLAP\\x.clap' }),
    ).toBe(false);
    // ⛔ And not a folder that only ends like it (the review of the fix,
    // 2026-10-30): the scan is recursive and a user's own CLAP folder is
    // writable, so a nested `…\Common Files\CLAP\` inside it is not the place.
    expect(
      isBundledPlugin({
        ...takelight,
        path: 'C:\\Users\\x\\AppData\\Local\\Programs\\Common\\CLAP\\Common Files\\CLAP\\Freally Takelight.clap',
      }),
    ).toBe(false);
    // ⚠ The system folder on another drive, in any case, is still the place.
    expect(
      isBundledPlugin({
        ...takelight,
        path: 'D:\\PROGRAM FILES\\COMMON FILES\\CLAP\\Freally Takelight.clap',
      }),
    ).toBe(true);
  });
});

describe('⛔ a refused Add or Insert the pair in the Plugins place', () => {
  it('⛔ says the refusal where the press was, as every other place does', () => {
    // ▶ Found in M11's review (TASK-614.2): the Plugins list drew no refusal, so a refused
    // Add — or a refused *Insert the pair* — said its sentence only on the device rack,
    // out of sight while the editor showed the clip.
    inPlugins();
    useRack.setState({ refusal: 'Bass is frozen — unfreeze it to change its devices.' });
    render(<Browser />);
    expect(screen.getByTestId('browser-add-refusal')).toHaveTextContent(
      'Bass is frozen — unfreeze it to change its devices.',
    );
  });
});
