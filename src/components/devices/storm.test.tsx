/**
 * ⛔⛔ **WAVELYNE STORM'S FACE** — TASK-467–469: the storm map drawn and edited (its zones, its
 * bolts, the listener) by pointer and by keys, one undo step a gesture; its presets; and the
 * render option, its three layers rendered as files.
 */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { StormMap } from '../../bindings/StormMap';
import { callBackend, callBackendResult } from '../../lib/backend';
import { useRack } from '../../state/plugins';
import { refreshOpenDevicePanel } from './openPanel';
import { StormFace } from './StormFace';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const MAP: StormMap = {
  version: 1,
  listener: { x: 0, y: 0, height: 1.7 },
  zones: [
    { x: -4, y: 3, radius: 2, surface: 'tinRoof', gainDb: -3 },
    { x: 5, y: 4, radius: 3, surface: 'leaf', gainDb: 0 },
  ],
  bolts: [
    {
      points: [
        { x: 1900, y: 2900 },
        { x: 2400, y: 1750 },
      ],
      energy: 1,
      seed: 11,
    },
  ],
};

const PRESETS = [
  { index: 0, name: 'Tin Roof Drizzle', kind: 'Rain' },
  { index: 24, name: 'Distant Rumble', kind: 'Thunder' },
  { index: 61, name: 'Storm in the Pines', kind: 'Full Storm' },
];

let map: StormMap = MAP;

beforeEach(() => {
  map = structuredClone(MAP);
  vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) => {
    // ⚠ The backend keeps what it was sent, as the device does.
    if (command === 'storm_set_map') map = structuredClone(args?.map as StormMap);
    const answers: Record<string, unknown> = {
      storm_view: {
        map,
        branches: map.bolts.map(() => [
          [
            { x: 2000, y: 2500 },
            { x: 2600, y: 2300 },
          ],
        ]),
      },
      storm_presets: PRESETS,
      storm_set_map: { serial: 1 },
      storm_apply_preset: { seam: undefined, panel: null },
    };
    return Promise.resolve(answers[command] as never);
  });
  vi.mocked(callBackendResult).mockImplementation(() =>
    Promise.resolve({ value: ['a.wav', 'b.wav', 'c.wav'] } as never),
  );
});

afterEach(() => {
  vi.clearAllMocks();
});

async function shown() {
  render(<StormFace track="t1" device="d1" split={48} />);
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
  const svg = screen.getByTestId('storm-map');
  // ⚠ jsdom lays nothing out: the map is 500 × 312.5 px at the origin.
  svg.getBoundingClientRect = () =>
    ({
      left: 0,
      top: 0,
      width: 500,
      height: 312.5,
      right: 500,
      bottom: 312.5,
      x: 0,
      y: 0,
    }) as DOMRect;
  return svg;
}

/** The last map the face committed. */
function committed(): StormMap {
  const calls = vi
    .mocked(callBackend)
    .mock.calls.filter(([command]) => command === 'storm_set_map');
  const last = calls[calls.length - 1];
  expect(last, 'no map was committed').toBeDefined();
  return (last?.[1] as { map: StormMap }).map;
}

function commits(): number {
  return vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'storm_set_map')
    .length;
}

describe('Wavelyne Storm’s face', () => {
  it('⛔ draws the zones and the listener, and the bolts on the lightning map', async () => {
    await shown();
    expect(callBackend).toHaveBeenCalledWith('storm_view', { track: 't1', device: 'd1' });
    expect(screen.getAllByTestId(/^storm-zone-/)).toHaveLength(2);
    expect(screen.getByTestId('storm-listener')).toBeInTheDocument();
    expect(screen.queryByTestId('storm-bolt-0')).toBeNull();
    fireEvent.click(screen.getByRole('radio', { name: /Lightning/ }));
    expect(screen.getByTestId('storm-bolt-0')).toBeInTheDocument();
    expect(screen.getAllByTestId(/^storm-point-0-/)).toHaveLength(2);
    expect(screen.getByTestId('storm-branches-0')).toBeInTheDocument();
  });

  it('⛔ a zone dragged is one edit, committed when the drag ends', async () => {
    const svg = await shown();
    const zone = screen.getByTestId('storm-zone-0');
    // The map is 50 m across 500 px: 10 px a metre, the listener at (250, 156.25).
    fireEvent.pointerDown(zone, { clientX: 210, clientY: 126.25, pointerId: 1, button: 0 });
    fireEvent.pointerMove(svg, { clientX: 230, clientY: 126.25, pointerId: 1 });
    fireEvent.pointerMove(svg, { clientX: 260, clientY: 106.25, pointerId: 1 });
    expect(commits()).toBe(0);
    await act(async () => {
      fireEvent.pointerUp(svg, { clientX: 260, clientY: 106.25, pointerId: 1 });
      await Promise.resolve();
    });
    expect(commits()).toBe(1);
    const moved = committed().zones[0];
    expect(moved?.x).toBeCloseTo(1, 6);
    expect(moved?.y).toBeCloseTo(5, 6);
  });

  it('⛔ a zone moves by keys, and the arrows are one edit when they stop', async () => {
    await shown();
    const zone = screen.getByTestId('storm-zone-1');
    zone.focus();
    fireEvent.keyDown(zone, { key: 'ArrowRight' });
    fireEvent.keyDown(zone, { key: 'ArrowRight' });
    fireEvent.keyDown(zone, { key: 'ArrowUp', shiftKey: true });
    expect(commits()).toBe(0);
    await act(async () => {
      fireEvent.keyUp(zone, { key: 'ArrowUp' });
      await Promise.resolve();
    });
    expect(commits()).toBe(1);
    expect(committed().zones[1]?.x).toBeCloseTo(6, 6);
    expect(committed().zones[1]?.y).toBeCloseTo(9, 6);
  });

  it('⛔ a zone is added, its surface changed, and removed — each its own edit', async () => {
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('storm-add-zone'));
      await Promise.resolve();
    });
    expect(committed().zones).toHaveLength(3);
    fireEvent.click(screen.getByTestId('storm-zone-0'));
    await act(async () => {
      fireEvent.click(screen.getByTestId('storm-surface'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByRole('option', { name: /Pond/ }));
      await Promise.resolve();
    });
    expect(committed().zones[0]?.surface).toBe('pond');
    await act(async () => {
      fireEvent.click(screen.getByTestId('storm-remove-zone'));
      await Promise.resolve();
    });
    expect(committed().zones).toHaveLength(2);
    expect(committed().zones[0]?.surface).toBe('leaf');
  });

  it('⛔ an eighth zone is the last: Add a zone is disabled and says why', async () => {
    map.zones = Array.from({ length: 8 }, (_, at) => ({
      x: at,
      y: 0,
      radius: 1,
      surface: 'concrete' as const,
      gainDb: 0,
    }));
    await shown();
    const add = screen.getByTestId('storm-add-zone');
    expect(add).toBeDisabled();
    expect(add.getAttribute('data-tip')).toMatch(/eight/i);
    fireEvent.click(add);
    expect(commits()).toBe(0);
    // ⚠ Nothing chosen, nothing to remove.
    expect(screen.getByTestId('storm-remove-zone')).toBeDisabled();
  });

  it('⛔ a bolt is drawn point by point and finished with Enter', async () => {
    const svg = await shown();
    fireEvent.click(screen.getByRole('radio', { name: /Lightning/ }));
    const draw = screen.getByTestId('storm-draw-bolt');
    fireEvent.click(draw);
    expect(draw).toHaveAttribute('aria-pressed', 'true');
    // The far map is 24 km across 500 px: 48 m a pixel.
    for (const [x, y] of [
      [300, 100],
      [320, 140],
      [310, 180],
    ] as const) {
      fireEvent.pointerDown(svg, { clientX: x, clientY: y, pointerId: 2, button: 0 });
    }
    await act(async () => {
      fireEvent.keyDown(svg, { key: 'Enter' });
      await Promise.resolve();
    });
    const bolts = committed().bolts;
    expect(bolts).toHaveLength(2);
    const drawn = bolts[1];
    expect(drawn?.points).toHaveLength(3);
    expect(drawn?.points[0]?.x).toBeCloseTo(2_400, 6);
    expect(drawn?.points[0]?.y).toBeCloseTo(2_700, 6);
    expect(draw).toHaveAttribute('aria-pressed', 'false');
  });

  it('⛔ a bolt’s branches are drawn anew, and the bolt removed', async () => {
    await shown();
    fireEvent.click(screen.getByRole('radio', { name: /Lightning/ }));
    fireEvent.click(screen.getByTestId('storm-point-0-0'));
    await act(async () => {
      fireEvent.click(screen.getByTestId('storm-new-branches'));
      await Promise.resolve();
    });
    expect(committed().bolts[0]?.seed).not.toBe(11);
    await act(async () => {
      fireEvent.click(screen.getByTestId('storm-remove-bolt'));
      await Promise.resolve();
    });
    expect(committed().bolts).toHaveLength(0);
  });

  it('⛔ a preset is applied through its own command, one undo step', async () => {
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('storm-presets'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByRole('option', { name: /Distant Rumble/ }));
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('storm_apply_preset', {
      track: 't1',
      device: 'd1',
      index: 24,
    });
  });

  it('⛔ the main key renders the three layers and says so', async () => {
    await shown();
    await act(async () => {
      fireEvent.click(screen.getByTestId('storm-render'));
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('storm_render_layers', {
      track: 't1',
      device: 'd1',
    });
    expect(screen.getByTestId('storm-said').textContent).toContain('3');
  });

  it('⛔ says how it is played, from its Split', async () => {
    await shown();
    expect(screen.getByTestId('storm-played').textContent).toContain('C3');
  });
});

/**
 * ⛔⛔ **THE MAP FOLLOWS THE PROJECT** — R5-1 of 488.2 (M3's R5-1 again, one face on).
 *
 * ▶ The map was read when the face opened and after its own edits, and after nothing else: an
 * undo of a zone added (or a peer's edit) left the old map drawn, and every gesture writes the
 * WHOLE map (`storm_set_map`), so the next nudge of any zone wrote the undone zone straight back.
 */
describe('⛔ the storm map follows the project', () => {
  beforeEach(() => {
    useRack.setState({
      view: {
        track: 't1',
        cards: [],
        totalLatencySamples: 0,
        totalLatencyMs: 0,
        collapsed: false,
        groups: [],
        drops: [],
      },
      panel: undefined,
      panelFor: 'd1',
    });
  });

  it('⛔ an undo reaches it, and the next gesture is built on the map the storm holds', async () => {
    await shown();
    expect(screen.getAllByTestId(/^storm-zone-/)).toHaveLength(2);
    // ⚠ Ctrl+Z took the tin roof back: the storm holds the leaves alone now. Every path that
    // moves the project re-reads the open panel (`state/windows.ts`'s `followTheProject`).
    const leaves = MAP.zones[1];
    if (leaves === undefined) throw new Error('the fixture lost its second zone');
    map = { ...structuredClone(MAP), zones: [structuredClone(leaves)] };
    await act(async () => {
      await refreshOpenDevicePanel();
    });
    expect(screen.getAllByTestId(/^storm-zone-/), 'the undone zone is still drawn').toHaveLength(1);
    const zone = screen.getByTestId('storm-zone-0');
    zone.focus();
    fireEvent.keyDown(zone, { key: 'ArrowRight' });
    await act(async () => {
      fireEvent.keyUp(zone, { key: 'ArrowRight' });
      await Promise.resolve();
    });
    expect(committed().zones, 'the undone zone was written back').toHaveLength(1);
    expect(committed().zones[0]?.surface).toBe('leaf');
    expect(committed().zones[0]?.x).toBeCloseTo(5.5, 6);
  });

  it('⛔ a read asked before the face’s own edit never draws over it — the next gesture builds on that edit', async () => {
    // ▶ VC-3 (488.2's verify pass): the newest-read ticket ordered the reads among themselves, but
    // an edit took none. A read asked before an edit (the last edit's own read, a follow) landed
    // after it and drew the map from before it, and the next gesture wrote that WHOLE map back.
    await shown();
    const base = vi.mocked(callBackend).getMockImplementation();
    if (base === undefined) throw new Error('the storm’s backend is not mocked');
    // ⚠ From here the storm takes each read and write in as it is asked, and answers when told.
    const waiting: { command: string; land: () => void }[] = [];
    vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) => {
      const answer = base(command, args);
      if (command !== 'storm_view' && command !== 'storm_set_map') return answer;
      return new Promise<never>((resolve) => {
        waiting.push({ command, land: () => void answer.then((value) => resolve(value as never)) });
      });
    });
    const land = async (command: string) => {
      const at = waiting.findIndex((one) => one.command === command);
      expect(at, `no ${command} on its way`).toBeGreaterThanOrEqual(0);
      const [one] = waiting.splice(at, 1);
      await act(async () => {
        one?.land();
        for (let turn = 0; turn < 6; turn += 1) await Promise.resolve();
      });
    };
    const zone = screen.getByTestId('storm-zone-1');
    const drawnX = () => Number(zone.querySelector('circle')?.getAttribute('cx'));
    const tap = async () => {
      await act(async () => {
        fireEvent.keyDown(zone, { key: 'ArrowRight' });
        fireEvent.keyUp(zone, { key: 'ArrowRight' });
        await Promise.resolve();
      });
    };
    zone.focus();
    // ⚠ Right, once: the leaves go 5 → 5.5 m, and the edit's own read is asked (the storm holds 5.5).
    await tap();
    await land('storm_set_map');
    // ⚠ Right again before that read answers: drawn at 6 m, and written.
    await tap();
    expect(drawnX()).toBeCloseTo(6, 6);
    // ⚠ The first edit's read lands now, late, holding 5.5 m.
    await land('storm_view');
    expect.soft(drawnX(), 'a read older than the edit drew over it').toBeCloseTo(6, 6);
    // ⚠ And a third Right builds on the second edit, never on the map from before it.
    await tap();
    expect(committed().zones[1]?.x, 'the second edit was lost').toBeCloseTo(6.5, 6);
  });
});
