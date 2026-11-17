/**
 * ⛔⛔ **ONE DOT FOR A WHOLE GROUP** — TASK-102, owner instruction 2026-09-04.
 *
 * ▶ *"When you group the effects/plugins together that it's just one dot that
 * fills and is hollow when it is on and off for the entire group."*
 *
 * ⛔ **The failures this file exists for are all green ones.** A header drawn
 * over the wrong run, a dot that writes the members' switches instead of the
 * group's, a fold that hides the header along with the devices, a group that
 * draws two headers because the cards were not contiguous — none of them
 * throws, and the rack looks plausible in every one.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DeviceCard } from '../../bindings/DeviceCard';
import type { DeviceGroup } from '../../bindings/DeviceGroup';
import { resetPluginsForTest, useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

import { DeviceRack } from './DeviceRack';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => false),
}));

function card(id: string, group: number | null): DeviceCard {
  return {
    id,
    name: id,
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

function group(id: number, overrides: Partial<DeviceGroup> = {}): DeviceGroup {
  return { id, name: `Group ${id}`, enabled: true, collapsed: false, ...overrides };
}

/** A rack of four devices, the middle two in one group. */
function rack(groups: DeviceGroup[], cards: DeviceCard[]): void {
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

/** What `device_group_enabled` was asked for, if it was asked at all. */
function askedToSwitch(): Record<string, unknown> | undefined {
  return vi
    .mocked(callBackend)
    .mock.calls.find(([command]) => command === 'device_group_enabled')?.[1];
}

beforeEach(() => {
  resetPluginsForTest();
  vi.mocked(callBackend).mockClear();
});

describe('a producer-defined group in the rack', () => {
  it('⛔ draws ONE header over the run, not one per device', () => {
    rack([group(1)], [card('a', null), card('b', 1), card('c', 1), card('d', null)]);
    render(<DeviceRack />);

    expect(screen.getAllByTestId('device-groupbar-1')).toHaveLength(1);
    expect(screen.getByTestId('group-name-1').textContent).toBe('Group 1');
  });

  it('⛔⛔ its ONE dot switches the whole group', () => {
    // ⚠ **The group's own switch, never the members'.** A dot that wrote the
    // members would destroy the one device inside the group a producer had
    // bypassed on purpose — see `wavelyne_project::groups::set_group_enabled`.
    rack([group(1)], [card('b', 1), card('c', 1)]);
    render(<DeviceRack />);

    fireEvent.click(screen.getByTestId('group-power-1'));

    const asked = askedToSwitch();
    expect(asked, 'the group dot asked the seam for nothing').toBeDefined();
    expect(asked?.group).toBe(1);
    expect(asked?.enabled).toBe(false);
    // ⛔ And it did NOT reach for the devices.
    expect(
      vi.mocked(callBackend).mock.calls.some(([command]) => command === 'device_set_enabled'),
      'the group dot wrote the members individual switches',
    ).toBe(false);
  });

  it('is filled when the group is on and hollow when it is off', () => {
    rack([group(1, { enabled: false })], [card('b', 1), card('c', 1)]);
    render(<DeviceRack />);
    expect(screen.getByTestId('group-power-1').dataset.on).toBe('false');
    expect(screen.getByTestId('group-power-1').getAttribute('aria-pressed')).toBe('false');
    // ⛔ The same light as each card's (2026-11-17): one dot means one thing in the rack.
    expect(screen.getByTestId('group-power-1')).toHaveClass('wavelyne-lamp-toggle');
  });

  it('⛔ a folded group hides its DEVICES and keeps its header', () => {
    // ▶ *"Collapse them by their groups."* A fold that took the header with it
    // would leave a producer with no way to unfold it.
    rack([group(1, { collapsed: true })], [card('a', null), card('b', 1), card('c', 1)]);
    render(<DeviceRack />);

    expect(screen.queryByTestId('device-groupbar-1')).not.toBeNull();
    expect(screen.queryByTestId('device-card-b')).toBeNull();
    expect(screen.queryByTestId('device-card-c')).toBeNull();
    // ⚠ And a device outside the group is untouched by its fold.
    expect(screen.queryByTestId('device-card-a')).not.toBeNull();
  });

  it('the fold button says which way it goes', () => {
    rack([group(1)], [card('b', 1), card('c', 1)]);
    render(<DeviceRack />);
    expect(screen.getByTestId('group-fold-1').getAttribute('aria-expanded')).toBe('true');

    fireEvent.click(screen.getByTestId('group-fold-1'));
    const asked = vi
      .mocked(callBackend)
      .mock.calls.find(([command]) => command === 'device_group_collapsed')?.[1];
    expect(asked?.collapsed).toBe(true);
  });

  it('⛔ ungrouping asks the seam and names the group', () => {
    rack([group(1)], [card('b', 1), card('c', 1)]);
    render(<DeviceRack />);

    fireEvent.click(screen.getByTestId('group-ungroup-1'));
    const asked = vi
      .mocked(callBackend)
      .mock.calls.find(([command]) => command === 'device_ungroup')?.[1];
    expect(asked?.group).toBe(1);
  });

  it('a rack with no groups draws no headers at all', () => {
    // ⚠ Which is every project written before TASK-102, and most tracks after.
    rack([], [card('a', null), card('b', null)]);
    render(<DeviceRack />);
    expect(screen.queryByTestId('device-groupbar-1')).toBeNull();
  });
});

// ── RENAMING A GROUP, WHICH NOTHING COULD DO ─────────────────────────────────

/**
 * ⛔⛔ **EVERY GROUP WAS CALLED *NEW GROUP*, FOR EVER.**
 *
 * ▶ Wiring review, 2026-09-17. `renameGroup` exists in `state/plugins.ts` and
 * reaches `device_group_rename`, which is registered in `invoke_handler!` and
 * handled. ⛔ **Nothing called it.** `DeviceRack` imported `groupDevices`,
 * `ungroupDevices`, `setGroupEnabled` and `setGroupCollapsed`, and not this one
 * — so a producer with three groups on a track had three identical headers and
 * no way to tell them apart.
 *
 * ⚠ **Double-click to a field, Enter or blur commits, Escape puts it back** —
 * the same idiom `TrackHeader` uses for a track name, because a producer who
 * learns it once should not have to learn it twice.
 */
describe('renaming a group', () => {
  it('⛔⛔ commits the new name to the seam', () => {
    rack([group(1)], [card('b', 1), card('c', 1)]);
    render(<DeviceRack />);

    fireEvent.doubleClick(screen.getByTestId('group-name-1'));
    const field = screen.getByTestId('group-rename-1');
    fireEvent.change(field, { target: { value: 'Drum bus' } });
    fireEvent.blur(field);

    const asked = vi
      .mocked(callBackend)
      .mock.calls.find(([command]) => command === 'device_group_rename')?.[1];
    expect(asked, 'renaming a group reached no backend at all').toBeDefined();
    expect(asked?.group).toBe(1);
    expect(asked?.name).toBe('Drum bus');
  });

  it('⚠ opens no field until it is double-clicked', () => {
    // ⚠ A rack of forty devices with an editable field in every group header is
    // forty tab stops a producer did not ask for.
    rack([group(1)], [card('b', 1), card('c', 1)]);
    render(<DeviceRack />);
    expect(screen.queryByTestId('group-rename-1')).toBeNull();
    expect(screen.getByTestId('group-name-1')).toBeTruthy();
  });

  it('⛔ Escape puts the old name back and sends nothing', () => {
    rack([group(1)], [card('b', 1), card('c', 1)]);
    render(<DeviceRack />);

    fireEvent.doubleClick(screen.getByTestId('group-name-1'));
    const field = screen.getByTestId('group-rename-1');
    fireEvent.change(field, { target: { value: 'Half typed' } });
    fireEvent.keyDown(field, { key: 'Escape' });
    fireEvent.blur(field);

    expect(
      vi.mocked(callBackend).mock.calls.find(([command]) => command === 'device_group_rename'),
      'Escape sent the half-typed name anyway',
    ).toBeUndefined();
  });

  /**
   * ⚠ **An empty name is refused, and so is the one it already had.**
   *
   * ⛔ A group called nothing is a header with no label; a rename to the same
   * string is a round trip and an undo step for no change.
   */
  it('⚠ sends nothing for an empty name or an unchanged one', () => {
    rack([group(1)], [card('b', 1), card('c', 1)]);
    render(<DeviceRack />);

    fireEvent.doubleClick(screen.getByTestId('group-name-1'));
    fireEvent.change(screen.getByTestId('group-rename-1'), { target: { value: '   ' } });
    fireEvent.blur(screen.getByTestId('group-rename-1'));

    fireEvent.doubleClick(screen.getByTestId('group-name-1'));
    fireEvent.change(screen.getByTestId('group-rename-1'), { target: { value: 'Group 1' } });
    fireEvent.blur(screen.getByTestId('group-rename-1'));

    expect(
      vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'device_group_rename'),
    ).toEqual([]);
  });

  /**
   * ⚠ **A key pressed in the field does not reach the shortcut dispatcher.**
   *
   * ⛔ `useShortcuts` binds bare keys — `B` for the blade, `Space` for the
   * transport, `P` for the pencil. Without `stopPropagation` a producer typing
   * *Bass bus* starts the transport and switches tool twice on the way.
   */
  it('⛔ keeps the typed keys out of the shortcut dispatcher', () => {
    rack([group(1)], [card('b', 1), card('c', 1)]);
    render(<DeviceRack />);

    fireEvent.doubleClick(screen.getByTestId('group-name-1'));
    const field = screen.getByTestId('group-rename-1');
    let reached = 0;
    const listener = () => {
      reached += 1;
    };
    window.addEventListener('keydown', listener);
    fireEvent.keyDown(field, { key: 'B' });
    window.removeEventListener('keydown', listener);

    expect(reached, 'a key typed into the name reached the window').toBe(0);
  });
});

/**
 * ⛔⛔ **A DEVICE CAN BE ADDED TO A GROUP THAT ALREADY EXISTS** — TASK-102.
 *
 * ▶ Owner, 2026-09-04: *"you need to be able to group them together."* A group
 * could be MADE from ticked devices, but `addToGroup` — and the backend's
 * `device_group_add` behind it — had no caller: once a group existed, the only
 * way to grow it was to ungroup and group again, losing its name and its switch.
 */
describe('adding to a group that exists', () => {
  it('⛔ puts the ticked devices into the group whose header is pressed', () => {
    rack([group(1)], [card('a', null), card('b', 1), card('c', 1), card('d', null)]);
    render(<DeviceRack />);

    fireEvent.click(screen.getByTestId('device-pick-a').querySelector('input') as HTMLElement);
    fireEvent.click(screen.getByTestId('group-add-1'));

    const asked = vi
      .mocked(callBackend)
      .mock.calls.filter(([command]) => command === 'device_group_add')
      .map(([, args]) => args);
    expect(asked).toEqual([{ track: 'track-1', device: 'a', group: 1 }]);
  });

  it('⚠ offers nothing while no device outside the group is ticked', () => {
    rack([group(1)], [card('a', null), card('b', 1), card('c', 1)]);
    render(<DeviceRack />);
    expect(screen.queryByTestId('group-add-1')).toBeNull();
  });
});
