/**
 * ⛔⛔ **GROUPING ABLETON'S WAY: SELECT THE CARDS' HEADS, CTRL+G** — the owner, 2026-11-17, of the
 * checkboxes between the cards: *"those were actually for grouping, i need to group the same way
 * as Ableton"*; *"yes, switch to Ableton's way instead of the checkboxes"*.
 *
 * ▶ A press on a card's head selects it (alone); Ctrl (Cmd) adds it to the selection or takes it
 * out; Shift selects the run from the last one pressed. A selected head is lit. With two or more
 * selected, Ctrl+G (or the rack header's Group) makes a group of them; Ctrl+Shift+G takes the
 * selected card's group apart; a group's *Add* takes the selected cards outside it. No checkbox is
 * left between the cards.
 */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DeviceCard } from '../../bindings/DeviceCard';
import type { DeviceGroup } from '../../bindings/DeviceGroup';
import { useShortcuts } from '../../lib/useShortcuts';
import { resetPluginsForTest, useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

import { DeviceRack } from './DeviceRack';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

function card(id: string, group: number | null = null): DeviceCard {
  return {
    id,
    name: `Device ${id}`,
    vendor: '',
    badge: 'STOCK',
    domain: 'audio',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: true,
    face: { visual: 'none', width: 'normal', headline: 3 },
    group,
    knobs: [],
  };
}

function rack(cards: DeviceCard[], groups: DeviceGroup[] = []): void {
  useMixer.setState({ selected: 'track-1' });
  useRack.setState({
    view: {
      track: 'track-1',
      cards,
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups,
      drops: [],
    },
  });
}

const head = (id: string) => screen.getByTestId(`device-select-${id}`);
const selected = (id: string) => head(id).getAttribute('aria-pressed') === 'true';
const asked = (command: string) =>
  vi.mocked(callBackend).mock.calls.find(([each]) => each === command)?.[1];

function Keys() {
  useShortcuts(true);
  return null;
}

beforeEach(() => {
  resetPluginsForTest();
  vi.mocked(callBackend).mockClear();
});

describe('⛔ selecting cards, Ableton’s way', () => {
  it('⛔ leaves no checkbox between the cards', () => {
    rack([card('a'), card('b')]);
    render(<DeviceRack />);
    expect(
      screen.getByTestId('device-rack').querySelectorAll('input[type="checkbox"]'),
    ).toHaveLength(0);
    expect(screen.queryByTestId('device-pick-a')).toBeNull();
  });

  it('a press on a card’s head selects it, alone, and lights its head', () => {
    rack([card('a'), card('b')]);
    render(<DeviceRack />);
    fireEvent.click(head('a'));
    expect(selected('a')).toBe(true);
    expect(screen.getByTestId('device-card-a')).toHaveAttribute('data-selected', 'true');
    fireEvent.click(head('b'));
    expect(selected('a')).toBe(false);
    expect(selected('b')).toBe(true);
  });

  it('Ctrl adds a card to the selection, and takes it out again', () => {
    rack([card('a'), card('b')]);
    render(<DeviceRack />);
    fireEvent.click(head('a'));
    fireEvent.click(head('b'), { ctrlKey: true });
    expect([selected('a'), selected('b')]).toEqual([true, true]);
    fireEvent.click(head('a'), { ctrlKey: true });
    expect([selected('a'), selected('b')]).toEqual([false, true]);
  });

  it('Shift selects the run from the last card pressed', () => {
    rack([card('a'), card('b'), card('c'), card('d')]);
    render(<DeviceRack />);
    fireEvent.click(head('b'));
    fireEvent.click(head('d'), { shiftKey: true });
    expect(['a', 'b', 'c', 'd'].map(selected)).toEqual([false, true, true, true]);
  });
});

describe('⛔ grouping what is selected', () => {
  it('offers Group with two selected, and groups exactly those', () => {
    rack([card('a'), card('b'), card('c')]);
    render(<DeviceRack />);
    fireEvent.click(head('a'));
    expect(screen.queryByTestId('rack-group')).toBeNull();
    fireEvent.click(head('c'), { ctrlKey: true });
    fireEvent.click(screen.getByTestId('rack-group'));
    expect(asked('device_group')).toMatchObject({ track: 'track-1', devices: ['a', 'c'] });
  });

  it('⛔ Ctrl+G groups the selection', async () => {
    rack([card('a'), card('b')]);
    render(
      <>
        <Keys />
        <DeviceRack />
      </>,
    );
    fireEvent.click(head('a'));
    fireEvent.click(head('b'), { ctrlKey: true });
    head('b').focus();
    await act(async () => {
      fireEvent.keyDown(head('b'), { key: 'g', code: 'KeyG', ctrlKey: true });
      await Promise.resolve();
    });
    expect(asked('device_group')).toMatchObject({ track: 'track-1', devices: ['a', 'b'] });
  });

  it('⛔ Ctrl+Shift+G takes the selected card’s group apart', async () => {
    rack(
      [card('a'), card('b', 1), card('c', 1)],
      [{ id: 1, name: 'Group 1', enabled: true, collapsed: false }],
    );
    render(
      <>
        <Keys />
        <DeviceRack />
      </>,
    );
    fireEvent.click(head('b'));
    head('b').focus();
    await act(async () => {
      fireEvent.keyDown(head('b'), { key: 'G', code: 'KeyG', ctrlKey: true, shiftKey: true });
      await Promise.resolve();
    });
    expect(asked('device_ungroup')).toEqual({ track: 'track-1', group: 1 });
  });

  it('a group’s Add takes the selected cards outside it', async () => {
    rack(
      [card('a'), card('b', 1), card('c', 1)],
      [{ id: 1, name: 'Group 1', enabled: true, collapsed: false }],
    );
    render(<DeviceRack />);
    fireEvent.click(head('a'));
    await act(async () => {
      fireEvent.click(screen.getByTestId('group-add-1'));
      await Promise.resolve();
    });
    expect(asked('device_group_add')).toEqual({ track: 'track-1', device: 'a', group: 1 });
  });
});

describe('⛔ a group drawn Ableton’s way: one frame round its cards, its header across the top', () => {
  it('⛔ holds its members, and only them, under its header', () => {
    rack(
      [card('a'), card('b', 1), card('c', 1), card('d')],
      [{ id: 1, name: 'Group 1', enabled: true, collapsed: false }],
    );
    render(<DeviceRack />);
    const frame = screen.getByTestId('device-group-frame-1');
    const bar = screen.getByTestId('device-groupbar-1');
    expect(frame.contains(bar)).toBe(true);
    for (const id of ['b', 'c'])
      expect(frame.contains(screen.getByTestId(`device-card-${id}`))).toBe(true);
    for (const id of ['a', 'd'])
      expect(frame.contains(screen.getByTestId(`device-card-${id}`))).toBe(false);
    // ⚠ The header comes before the cards it heads, never beside one of them.
    const members = frame.querySelector('.wavelyne-device-grouprow');
    expect(members?.contains(bar)).toBe(false);
    expect(bar.compareDocumentPosition(screen.getByTestId('device-card-b'))).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
  });

  it('a folded group keeps its frame and header, its cards put away', () => {
    rack(
      [card('a'), card('b', 1), card('c', 1)],
      [{ id: 1, name: 'Group 1', enabled: true, collapsed: true }],
    );
    render(<DeviceRack />);
    expect(screen.getByTestId('device-group-frame-1')).toHaveAttribute('data-collapsed', 'true');
    expect(screen.getByTestId('device-groupbar-1')).toBeInTheDocument();
    expect(screen.queryByTestId('device-card-b')).toBeNull();
  });
});
