/**
 * ⛔⛔ **CHAINS — THE ROCK GUITARS AS A READY CHAIN, ON THE BROWSER'S SHELF** —
 * TASK-374A.
 *
 * ▶ *"Two chain presets in the browser, Overdriven Guitar and Distortion
 * Guitar"*. The shelf is Rust's (`browser_chains`) and so is the load
 * (`chain_factory_load`, one undo step): what is held here is that the page
 * lists what Rust ships, finds a chain by any device in it, loads the one
 * pressed onto the selected track, and shows Rust's refusal where the press was.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { ChainRow } from '../../bindings/ChainRow';
import type { ChannelStrip } from '../../bindings/ChannelStrip';
import '../../i18n';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetChainsForTest } from '../../state/chains';
import { useRack } from '../../state/plugins';
import { setPreviewFilter } from '../../state/preview';
import { useMixer } from '../../state/seam';

import { Browser } from './Browser';

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

const { callBackend, callBackendResult } = await import('../../lib/backend');

const AFTER = ['Wavelyne Guitar Amp', 'Wavelyne Delay', 'Wavelyne Reverb'];
const GUITAR = { group: 'guitars', role: null, flavour: null } as const;
const SHELF: readonly ChainRow[] = [
  {
    id: 'overdriven-guitar',
    name: 'Overdriven Guitar',
    devices: ['Electric Guitar', ...AFTER],
    ...GUITAR,
  },
  {
    id: 'distortion-guitar',
    name: 'Distortion Guitar',
    devices: ['Electric Guitar', ...AFTER],
    ...GUITAR,
  },
  // ⛔ TASK-679H: a vocal chain, named by its words.
  {
    id: 'rap-lead-trap',
    name: 'Rap Lead · Trap',
    devices: ['Wavelyne EQ', 'Wavelyne De-Esser', 'Wavelyne Compressor'],
    group: 'rap',
    role: 'rapLead',
    flavour: 'trap',
  },
];

const settle = async (): Promise<void> => {
  await act(async () => {
    for (let at = 0; at < 6; at += 1) await Promise.resolve();
  });
};

const sent = (command: string): unknown[] =>
  [...vi.mocked(callBackend).mock.calls, ...vi.mocked(callBackendResult).mock.calls]
    .filter(([name]) => name === command)
    .map(([, args]) => args);

function atChains(): void {
  useBrowser.setState({
    history: { entries: [{ kind: 'categories' }, { kind: 'place', place: 'chains' }], cursor: 1 },
    devices: [],
  });
}

function select(kind: 'midi' | 'audio'): void {
  useMixer.setState({
    selected: 'track-1',
    strips: [{ trackId: 'track-1', kind } as unknown as ChannelStrip],
  });
}

beforeEach(() => {
  resetBrowserForTest();
  resetChainsForTest();
  setPreviewFilter('');
  vi.mocked(callBackend).mockReset();
  vi.mocked(callBackendResult).mockReset();
  vi.mocked(callBackend).mockImplementation((command: string) => {
    switch (command) {
      case 'browser_chains':
        return Promise.resolve([...SHELF]);
      case 'browser_place':
        return Promise.resolve([]);
      case 'browser_home':
        return Promise.resolve({ places: [], roots: [], kits: [] });
      default:
        return Promise.resolve(undefined);
    }
  });
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({}));
  useRack.setState({ refusal: undefined });
  useMixer.setState({ selected: null, strips: [] });
});

describe('⛔ TASK-374A — the factory chains', () => {
  it('⛔ lists the two rock guitars Rust ships, each by its devices in order', async () => {
    atChains();
    render(<Browser />);
    await settle();

    const list = screen.getByTestId('chains-list');
    expect(within(list).getByTestId('chain-overdriven-guitar')).toHaveTextContent(
      'Overdriven Guitar',
    );
    // ⛔ The amp, then the delay and the room AFTER it — the point of the chain.
    expect(screen.getByTestId('chain-distortion-guitar')).toHaveTextContent(
      'Electric Guitar › Wavelyne Guitar Amp › Wavelyne Delay › Wavelyne Reverb',
    );
    // ⚠ Nothing to load onto until a track is selected.
    expect(screen.getByTestId('chain-load-overdriven-guitar')).toBeDisabled();
  });

  it('⛔ loads the chain pressed onto the selected track, as Rust’s one gesture', async () => {
    select('midi');
    atChains();
    render(<Browser />);
    await settle();

    fireEvent.click(screen.getByTestId('chain-load-distortion-guitar'));
    await settle();
    expect(sent('chain_factory_load')).toEqual([{ track: 'track-1', chain: 'distortion-guitar' }]);
  });

  it('⚠ an audio track is refused in Rust’s own words, where the press was', async () => {
    select('audio');
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      Promise.resolve(
        command === 'chain_factory_load'
          ? { error: 'an instrument or a note device needs a MIDI track, not an audio one' }
          : {},
      ),
    );
    atChains();
    render(<Browser />);
    await settle();

    fireEvent.click(screen.getByTestId('chain-load-overdriven-guitar'));
    await settle();
    expect(screen.getByTestId('browser-add-refusal')).toHaveTextContent('needs a MIDI track');
  });

  it('⛔ TASK-679H: the vocal chains in their groups, each named by its words', async () => {
    atChains();
    render(<Browser />);
    await settle();
    expect(screen.getByTestId('chains-group-guitars')).toHaveTextContent('Guitars');
    const rap = screen.getByTestId('chains-group-rap');
    expect(rap).toHaveTextContent('Rap');
    expect(within(rap).getByTestId('chain-rap-lead-trap')).toHaveTextContent('Rap Lead · Trap');
    // Found by its words and by a device in it.
    act(() => setPreviewFilter('trap'));
    expect(screen.getByTestId('chain-rap-lead-trap')).toBeInTheDocument();
    expect(screen.queryByTestId('chains-group-guitars')).not.toBeInTheDocument();
  });

  it('⚠ the search finds a chain by any device in it', async () => {
    atChains();
    render(<Browser />);
    await settle();

    act(() => setPreviewFilter('distortion'));
    expect(screen.queryByTestId('chain-overdriven-guitar')).not.toBeInTheDocument();
    expect(screen.getByTestId('chain-distortion-guitar')).toBeInTheDocument();
    act(() => setPreviewFilter('wavelyne reverb'));
    expect(screen.getByTestId('chain-overdriven-guitar')).toBeInTheDocument();
    expect(screen.getByTestId('chain-distortion-guitar')).toBeInTheDocument();
  });
});
