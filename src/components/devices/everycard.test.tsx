/**
 * ⛔⛔ **EVERY STOCK DEVICE'S CARD AND ITS EXPANDED FACE, ALL OF THEM** — the owner, 2026-11-17:
 * *"you need all ui cards completely done with the main knobs and the expanded one's done with all
 * the knobs before rebuilding the release version"*, and earlier the same morning *"ensure that
 * you do the ui cards the right way for all the plugins, not just some of them"*.
 *
 * ▶ For every device of the roster (`look/roster.json`, the backend's own answer for each):
 * - **its small card** (Ableton's): the light first in its head, the arrow beside it, and every
 *   one of its main knobs (`CARD_CONTROLS`) on it, each named;
 * - **its expanded card**: the rack drawn as the producer has it, the device's face open under
 *   its card (what the arrow opens), and every control the device has reachable on it, walking
 *   every tab, kind and unit the face shows.
 *
 * ⚠ The release app's half of this is `scripts/probe-features/devices-rack-fold.mjs`, on all of
 * them too. This one runs before any build: what it finds is fixed before one is made.
 */
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { afterEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { CardKnob } from '../../bindings/CardKnob';
import type { DeviceCard } from '../../bindings/DeviceCard';
import type { DevicePanelView } from '../../bindings/DevicePanelView';
import type { PanelParam } from '../../bindings/PanelParam';
import { PLUGIN_DRAG_GROUP } from '../../lib/pointerDrag';
import { resetPluginsForTest, useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

import { DeviceCardView } from './DeviceCard';
import { DeviceRack } from './DeviceRack';
import { LOOKS } from './look/layouts';
import roster from './look/roster.json';

/**
 * ⚠ A sweep over a whole face takes seconds: 2.5–3.5 s alone, past vitest's 5 s default with
 * the full suite beside a cargo build on half the CPU (676.4's run, 2026-11-18). The work is the
 * sweep's, not a hang; what it checks is reachability, never speed.
 */
const SWEEP_TIMEOUT_MS = 30_000;

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then((value) => ({ value })),
  hasBackend: () => true,
}));

interface RosterDevice {
  readonly name: string;
  readonly domain: string;
  readonly card: readonly string[];
  readonly face: DeviceCard['face'];
  readonly params: readonly PanelParam[];
}

const DEVICES = roster.devices as unknown as Record<string, RosterDevice>;
const TYPES = Object.keys(DEVICES).sort();
/**
 * ⛔ **The faces that choose their unit their own way, and the test of each that reaches every
 * control.** EQ's bands are picked on its curve, Shaper's tabs by each kind, Grain Layers' layers,
 * LFOs and envelopes from what the engine says it holds, and so on: each face's own test walks it
 * with the engine's answers in hand. This file opens each by its arrow and finds its main controls;
 * the walk of every one is that test's, named here and held to its file so the pointer cannot rot.
 */
const OWN_WALKS: Readonly<Record<string, readonly [file: string, title: string]>> = {
  compressor: ['m12faces/flagship.test.tsx', 'draws its groups and reaches every control'],
  eq: [
    'm12faces/flagship.test.tsx',
    'reaches every control: a band at a time, its dynamics, and the device-wide ones',
  ],
  resonance: ['m12faces/flagship.test.tsx', 'reaches every control in both modes'],
  multiband: [
    'dynfaces.test.tsx',
    'Wavelyne Multiband: all 166, a band at a time, its detail and the device’s behind tabs',
  ],
  transient_shaper: [
    'dynfaces.test.tsx',
    'Wavelyne Transient Shaper: all 45, its envelope, bands, spectral mode and stereo behind tabs',
  ],
  grain_layers: [
    'grainlayers/grainlayers.test.tsx',
    '⛔ draws every one of its 199 controls, a layer, an LFO and an envelope at a time',
  ],
  shaper: [
    'shaper/shaper.test.tsx',
    'reaches every one of the 335 controls: the stack’s switches and each tab, for every kind',
  ],
  stutter: ['m13c/m13c.test.tsx', '⛔ draws every control exactly once, a lane at a time'],
  wavetable: [
    'wavetable/wavetable.test.tsx',
    '⛔⛔ draws every one of its controls somewhere, each reachable',
  ],
};

/** Every `{ id, sync }` cell of `type`'s look: a time and the Sync that rides with it. */
function syncsOf(type: string): Map<string, string> {
  const found = new Map<string, string>();
  const visit = (value: unknown): void => {
    if (Array.isArray(value)) {
      for (const each of value) visit(each);
    } else if (value !== null && typeof value === 'object') {
      const cell = value as { id?: unknown; sync?: unknown };
      if (typeof cell.id === 'string' && typeof cell.sync === 'string')
        found.set(cell.id, cell.sync);
      for (const each of Object.values(value)) visit(each);
    }
  };
  visit(LOOKS[type]);
  return found;
}

const TRACK = '11111111-1111-4111-8111-111111111111';
const ID = '22222222-2222-4222-8222-222222222222';

/** `type`'s card as the backend sends it: its main knobs at their own index on the device. */
function cardOf(type: string): DeviceCard {
  const device = DEVICES[type] as RosterDevice;
  const knobs: CardKnob[] = device.card.map((id) => {
    const at = device.params.findIndex((param) => param.id === id);
    return { at, param: device.params[at] as PanelParam };
  });
  return {
    id: ID,
    name: device.name,
    vendor: '',
    badge: 'STOCK',
    typeId: type,
    domain: device.domain,
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: false,
    face: device.face,
    group: null,
    knobs,
  };
}

/** `type`'s whole panel, as `device_panel` answers it. */
function panelOf(type: string): DevicePanelView {
  const device = DEVICES[type] as RosterDevice;
  return {
    id: ID,
    typeId: type,
    name: device.name,
    whatItIs: '',
    latencySamples: 0,
    latencyMs: 0,
    params: [...device.params],
    face: device.face,
    curve: [],
    transfer: [],
    reductionDb: null,
    correlation: null,
    movedNotes: null,
    voiceOverflow: null,
  };
}

/**
 * Every control id the page shows now: each cell's `data-control`, each `…param-<id>` test id, and
 * a time's Sync where its time's cell carries it (`data-synced`, its link switch beside the name).
 */
function shown(into: Set<string>, ids: readonly string[], syncs: Map<string, string>): void {
  for (const element of document.querySelectorAll('[data-control]')) {
    const id = element.getAttribute('data-control') ?? '';
    into.add(id);
    const sync = syncs.get(id);
    if (sync !== undefined && element.hasAttribute('data-synced')) into.add(sync);
  }
  for (const element of document.querySelectorAll('[data-testid*="param-"]')) {
    const testId = element.getAttribute('data-testid') ?? '';
    const tail = testId.slice(testId.lastIndexOf('param-') + 'param-'.length);
    // ⚠ A segmented switch's choices wear `…param-<id>-<n>`, a time's switch `…-sync`: the
    // longest id the tail starts with is the control.
    const found = ids.filter((id) => tail === id || tail.startsWith(`${id}-`));
    const longest = found.sort((a, b) => b.length - a.length)[0];
    if (longest !== undefined) into.add(longest);
  }
}

/** Each unit of the run the page shows now (its caps, or its dropdown's every entry), `then` after each. */
function eachUnit(then: () => void): void {
  const unit = document.querySelector('[data-testid$="-unit"]');
  if (unit === null) return;
  if (unit.getAttribute('role') === 'radiogroup') {
    const caps = within(unit as HTMLElement).queryAllByRole('radio').length;
    for (let at = 0; at < caps; at += 1) {
      const fresh = document.querySelector('[data-testid$="-unit"]');
      const cap = fresh === null ? null : within(fresh as HTMLElement).queryAllByRole('radio')[at];
      if (cap === undefined || cap === null) continue;
      fireEvent.click(cap);
      then();
    }
    return;
  }
  const testId = unit.getAttribute('data-testid') ?? '';
  const count = Number(unit.closest('.wavelyne-look-units')?.getAttribute('data-count') ?? 0);
  for (let pick = 1; pick <= count; pick += 1) {
    const fresh = document.querySelector(`[data-testid="${testId}"]`);
    if (fresh === null) continue;
    fireEvent.click(fresh);
    const option = document.querySelector(
      `[data-testid="${testId}-list"] [data-value="${String(pick)}"]`,
    );
    if (option !== null) fireEvent.click(option);
    then();
  }
}

/** Each kind the page shows now (and each unit of each), `then` after each. */
function eachKind(then: () => void): void {
  const kinds = document.querySelector('[data-testid$="-kind"]');
  const count = kinds === null ? 1 : within(kinds as HTMLElement).queryAllByRole('radio').length;
  for (let at = 0; at < Math.max(1, count); at += 1) {
    const fresh = document.querySelector('[data-testid$="-kind"]');
    const cap =
      fresh === null ? undefined : within(fresh as HTMLElement).queryAllByRole('radio')[at];
    if (cap !== undefined) {
      fireEvent.click(cap);
      then();
    }
    eachUnit(then);
  }
}

/**
 * Every tab, kind and unit the face shows, pressed in turn until nothing new appears, `then`
 * after each (the walk `look.test.tsx` makes of the reverb and the delay, on every face). ⚠ A tab
 * can show tabs of its own (a rack in a rack), so the walk goes round again while it finds any it
 * has not pressed.
 */
function walk(panel: HTMLElement, then: () => void): void {
  then();
  eachKind(then);
  const pressed = new Set<string>();
  const keyOf = (element: Element, at: number) =>
    `${element.getAttribute('data-testid') ?? ''}|${element.textContent ?? ''}|${String(at)}`;
  for (let round = 0; round < 6; round += 1) {
    let fresh = 0;
    const tabs = [...panel.querySelectorAll('[role="tab"]')];
    for (const [at, tab] of tabs.entries()) {
      const key = keyOf(tab, at);
      if (pressed.has(key) || !tab.isConnected) continue;
      pressed.add(key);
      fresh += 1;
      fireEvent.click(tab);
      then();
      eachKind(then);
    }
    if (fresh === 0) break;
  }
}

afterEach(() => {
  cleanup();
  resetPluginsForTest();
  vi.clearAllMocks();
});

describe.each(TYPES)('⛔ %s', (type) => {
  const device = DEVICES[type] as RosterDevice;

  it('its small card: the light, the arrow, and every one of its main knobs, named', () => {
    render(
      <DeviceCardView
        card={cardOf(type)}
        index={0}
        reorder={{ group: PLUGIN_DRAG_GROUP }}
        dragging={false}
        onBypass={vi.fn()}
        onRemove={vi.fn()}
        onOpenEditor={vi.fn()}
        onReload={vi.fn()}
        onLocate={vi.fn()}
        onParam={vi.fn()}
      />,
    );
    expect(device.card.length, 'a card with no main knobs').toBeGreaterThan(0);
    const head = screen
      .getByTestId(`device-card-${ID}`)
      .querySelector('.wavelyne-device-card-head');
    const buttons = [...(head?.querySelectorAll('button') ?? [])];
    expect(buttons[0]).toHaveClass('wavelyne-lamp-toggle');
    expect(buttons[1]).toBe(screen.getByTestId(`device-open-${ID}`));
    const reached = new Set<string>();
    shown(
      reached,
      device.params.filter((param) => param.retired !== true).map((param) => param.id),
      syncsOf(type),
    );
    for (const id of device.card) {
      // ⚠ A delay's Sync rides in its Time's cell: synced, the card shows the division in the
      // knob's place; its switch is the face's (`SyncedCell`).
      expect(reached.has(id), `${id} is not on the card`).toBe(true);
    }
  });

  it(
    'its expanded card: its face open, every control it has reachable on it',
    { timeout: SWEEP_TIMEOUT_MS },
    async () => {
      const view = {
        track: TRACK,
        cards: [cardOf(type)],
        totalLatencySamples: 0,
        totalLatencyMs: 0,
        collapsed: false,
        groups: [],
        drops: [],
      };
      // ⚠ The engine answers the rack and the device's panel as it does in the app; anything else
      // a face asks for (its pictures, its library) is answered with nothing.
      callBackend.mockImplementation((command: string) =>
        Promise.resolve(
          (command === 'device_rack'
            ? view
            : command === 'device_panel'
              ? panelOf(type)
              : undefined) as unknown,
        ),
      );
      useMixer.setState({ selected: TRACK });
      useRack.setState({ view, collapsed: false, refusal: undefined });
      render(<DeviceRack />);
      // ⛔ Opened the producer's way: the arrow on its card's head.
      const arrow = await screen.findByTestId(`device-open-${ID}`);
      await act(async () => {
        fireEvent.click(arrow);
        await Promise.resolve();
      });
      const panel = await screen.findByTestId(`device-panel-${type}`);
      await waitFor(() => {
        expect(screen.getByTestId(`device-open-${ID}`)).toHaveAttribute('aria-pressed', 'true');
      });
      const ids = device.params.filter((param) => param.retired !== true).map((param) => param.id);
      const syncs = syncsOf(type);
      const reached = new Set<string>();
      walk(panel, () => {
        shown(reached, ids, syncs);
      });
      const own = OWN_WALKS[type];
      if (own !== undefined) {
        // ⛔ Its main controls are on it, opened by its arrow; every one is its own test's walk.
        const [file, title] = own;
        expect(readFileSync(join(__dirname, file), 'utf8'), `${file} lost its walk`).toContain(
          title,
        );
        expect(
          device.card.filter((id) => !reached.has(id)),
          'main controls not on the face',
        ).toEqual([]);
        return;
      }
      const missing = ids.filter((id) => !reached.has(id));
      expect(
        missing,
        `${String(missing.length)} of ${String(ids.length)} controls never shown`,
      ).toEqual([]);
    },
  );
});
