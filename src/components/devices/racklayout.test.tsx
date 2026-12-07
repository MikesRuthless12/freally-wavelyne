/**
 * ⛔⛔ **THE DEVICE RACK, LAID OUT** — THE LAYOUT PASS, TASK-437I (owner,
 * 2026-11-04: *"you just need to overall adjust the layout for "EVERY" panel so
 * that they are all modern and sleek, not just a bunch of buttons"*).
 *
 * The rack's header (Save chain, Recall chain, Group, Collapse), a group's bar
 * (fold, Add ticked, Ungroup) and every card's actions (Open, Reload, Remove,
 * Locate…) are small named icons with tooltips now. ⛔ The rack keeps no
 * rendered key of its own; the power dots — the hardware set's toggle keys —
 * and every knob are untouched. Nothing loses its name, its test id or its act.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DeviceCard } from '../../bindings/DeviceCard';
import type { DeviceGroup } from '../../bindings/DeviceGroup';
import { resetPluginsForTest, useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

import { DeviceRack } from './DeviceRack';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then((value) => ({ value })),
  hasBackend: vi.fn(() => true),
}));

const TRACK = '11111111-1111-4111-8111-111111111111';

function card(id: string, extra: Partial<DeviceCard> = {}): DeviceCard {
  return {
    id,
    name: id,
    vendor: 'Example',
    badge: 'CLAP',
    domain: 'audio',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: true,
    group: null,
    face: { visual: 'none', width: 'normal', headline: 3 },
    knobs: [],
    ...extra,
  };
}

function group(id: number, overrides: Partial<DeviceGroup> = {}): DeviceGroup {
  return { id, name: `Group ${id}`, enabled: true, collapsed: false, ...overrides };
}

function show(cards: DeviceCard[], groups: DeviceGroup[] = []): void {
  useMixer.setState({ selected: TRACK });
  useRack.setState({
    view: {
      track: TRACK,
      cards,
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups,
      drops: [],
    },
    collapsed: false,
    refusal: undefined,
  });
}

/**
 * Picks a card for a group, as the producer does since 2026-11-17: its head Ctrl-pressed, adding
 * it to the selection (Ableton's way; the tick between the cards is gone).
 */
function tick(id: string): void {
  fireEvent.click(screen.getByTestId(`device-select-${id}`), { ctrlKey: true });
}

beforeEach(() => {
  callBackend.mockClear();
  resetPluginsForTest();
});

describe('the device rack, laid out (TASK-437I)', () => {
  it('⛔ draws no rendered key in the rack, its header or its cards', () => {
    show([card('a'), card('b', { group: 1 }), card('c', { group: 1 })], [group(1)]);
    const { container } = render(<DeviceRack />);
    tick('a');
    expect(container.querySelectorAll('.wavelyne-hard-button')).toHaveLength(0);
  });

  // ⚠ A heavy render: its own time limit, as `321bb541` gave the two heavy tests on 2026-11-23
  // (lost in the 2026-11-26 recovery), so a machine busy with a CI run beside it does not fail
  // it on the default 5 s.
  it('⛔ puts the chain’s Save and Recall in the header as named icons', () => {
    show([card('a')]);
    render(<DeviceRack />);
    const save = screen.getByTestId('chain-preset-save-open');
    const recall = screen.getByTestId('chain-preset-recall');
    expect(save).toHaveClass('wavelyne-kit-cap');
    expect(recall).toHaveClass('wavelyne-kit-cap');
    expect(save).toHaveAccessibleName('Save chain');
    expect(recall).toHaveAccessibleName('Recall chain');
    expect(save).toHaveAttribute('data-tip', 'Save chain');
    // ⚠ The name field's confirm is an icon too, a tick.
    fireEvent.click(save);
    expect(save).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getByTestId('chain-preset-save')).toHaveClass('wavelyne-kit-cap');
    expect(screen.getByTestId('chain-preset-save')).toHaveAccessibleName('Save');
  }, 30_000);

  it('⛔ draws Group as an icon once two are ticked, and Collapse as an icon toggle', () => {
    show([card('a'), card('b')]);
    render(<DeviceRack />);
    const collapse = screen.getByTestId('rack-collapse');
    expect(collapse).toHaveClass('wavelyne-kit-cap');
    expect(collapse).toHaveAttribute('aria-pressed', 'false');
    expect(collapse).toHaveAccessibleName('Collapse');
    expect(screen.queryByTestId('rack-group')).toBeNull();
    tick('a');
    tick('b');
    const make = screen.getByTestId('rack-group');
    expect(make).toHaveClass('wavelyne-kit-cap');
    expect(make).toHaveAccessibleName('Group');
    fireEvent.click(make);
    expect(callBackend).toHaveBeenCalledWith('device_group', expect.anything());
  });

  it('⛔ draws a group’s fold, Add ticked and Ungroup as named icons', () => {
    show([card('a'), card('b', { group: 1 }), card('c', { group: 1 })], [group(1)]);
    render(<DeviceRack />);
    tick('a');
    const bar = screen.getByTestId('device-groupbar-1');
    for (const id of ['group-fold-1', 'group-add-1', 'group-ungroup-1']) {
      expect(within(bar).getByTestId(id), id).toHaveClass('wavelyne-kit-cap');
    }
    expect(screen.getByTestId('group-fold-1')).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getByTestId('group-fold-1')).toHaveAccessibleName('Collapse this group');
    expect(screen.getByTestId('group-add-1')).toHaveAccessibleName('Add selected');
    expect(screen.getByTestId('group-add-1')).toHaveAttribute('data-tip', 'Add selected');
    expect(screen.getByTestId('group-ungroup-1')).toHaveAccessibleName('Ungroup');
  });

  it('⛔ draws a card’s Open, Reload and Remove as named icons, their why in the description', () => {
    show([card('a')]);
    render(<DeviceRack />);
    for (const id of ['device-reload-a', 'device-remove-a']) {
      expect(screen.getByTestId(id), id).toHaveClass('wavelyne-kit-cap');
    }
    // ⚠ A hosted plugin's way into its own window stays worded, the card's width.
    expect(screen.getByTestId('device-open-a')).toHaveClass('wavelyne-textbutton');
    expect(screen.getByTestId('device-open-a')).toHaveAccessibleName('Open');
    expect(screen.getByTestId('device-reload-a')).toHaveAccessibleName('Reload');
    expect(screen.getByTestId('device-remove-a')).toHaveAccessibleName('Remove');
    // ⛔ The sentence that was each one's `title` is said with it.
    expect(screen.getByTestId('device-remove-a')).toHaveAccessibleDescription(/One undo/);
    expect(screen.getByTestId('device-reload-a')).toHaveAccessibleDescription(/Start the plugin/);
    fireEvent.click(screen.getByTestId('device-remove-a'));
    expect(callBackend).toHaveBeenCalledWith('device_remove', expect.anything());
  });

  it('⛔ draws a missing device’s Locate… as a named icon', () => {
    show([card('a', { missing: true })]);
    render(<DeviceRack />);
    const locate = screen.getByTestId('device-locate-a');
    expect(locate).toHaveClass('wavelyne-kit-cap');
    expect(locate).toHaveAccessibleName('Locate…');
  });

  it('⛔ brings an opened panel into view, so its face is never half off the rack’s edge', () => {
    // ▶ TASK-679C, the owner's note on the look's samples (*"the face is about 1,450 px wide, so
    // the Editor rack scrolls"*): a panel opens beside its card, after every card before it, and
    // the rack is a row that scrolls. Opened, it was wherever the row happened to stand. The
    // face is no wider than the rack shows now (`styles/lookfit.test.ts`), and the rack brings
    // it into view: the nearest edge, so a panel already whole on screen does not move.
    const scrolled = vi.fn();
    const own = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollIntoView');
    Element.prototype.scrollIntoView = scrolled;
    try {
      show([card('a', { badge: 'STOCK' }), card('b', { badge: 'STOCK' })]);
      render(<DeviceRack />);
      expect(scrolled).not.toHaveBeenCalled();
      act(() => {
        useRack.setState({
          panelFor: 'b',
          panel: {
            id: 'b',
            typeId: 'channel_strip',
            name: 'Wavelyne Channel Strip',
            whatItIs: 'a channel strip',
            latencySamples: 0,
            latencyMs: 0,
            params: [],
            face: { visual: 'none', width: 'normal', headline: 3 },
            curve: [],
            transfer: [],
            reductionDb: null,
            correlation: null,
            movedNotes: null,
            voiceOverflow: null,
          },
        });
      });
      expect(scrolled).toHaveBeenCalledTimes(1);
      expect(scrolled).toHaveBeenCalledWith({ block: 'nearest', inline: 'nearest' });
      expect(scrolled.mock.contexts[0]).toBe(screen.getByTestId('device-panel-channel_strip'));
    } finally {
      if (own === undefined) {
        Reflect.deleteProperty(Element.prototype, 'scrollIntoView');
      } else {
        Object.defineProperty(Element.prototype, 'scrollIntoView', own);
      }
    }
  });
});
