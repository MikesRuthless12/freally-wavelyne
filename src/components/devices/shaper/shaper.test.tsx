/**
 * ⛔⛔ **WAVELYNE SHAPER'S FACE** — TASK-654: the stack in the chain's order, switched and moved;
 * the curve drawn from the engine's own table and nothing before it answers; a point dragged and
 * written once; the tools as the device's own edits; a write built again when the shaper moved
 * under it; the playhead and the readings only where the engine reports them; copy and paste;
 * tap tempo; the bank; every control reachable; and the fleet's rules (the kit's toggles, no
 * inline cursor, the theme's colours only).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { ShaperBlock } from '../../../bindings/ShaperBlock';
import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import type { ShaperView } from '../../../bindings/ShaperView';
import { callBackend, callBackendResult } from '../../../lib/backend';
import type * as Plugins from '../../../state/plugins';
import { useProject } from '../../../state/project';
import { everyDrawnId, KIND_IDS } from './controls';
import { useCurveClipboard } from './live';
import { ShaperFace } from './ShaperFace';

/**
 * ⚠ A sweep over a whole face takes seconds: 2.5–3.5 s alone, past vitest's 5 s default with
 * the full suite beside a cargo build on half the CPU (676.4's run, 2026-11-18). The work is the
 * sweep's, not a hang; what it checks is reachability, never speed.
 */
const SWEEP_TIMEOUT_MS = 30_000;

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../../state/plugins', async (original) => ({
  ...(await original<typeof Plugins>()),
  landParamChanged: vi.fn(),
}));

const p = (x: number, y: number): ShaperPoint => ({ x, y, tension: 0, segment: 'curve' });
const RAMP = [p(0, 0), p(1, 1)];
const FLAT = [p(0, 0.5), p(1, 0.5)];
const LANE_B = [false, false, false, true, false, true, true, false, false, true, true];
/** The device's default chain: time and pitch first, the reverb last (`state::DEFAULT_ORDER`). */
const ORDER = [4, 8, 7, 6, 3, 9, 5, 0, 1, 2, 10].map((kind) => KIND_IDS[kind] ?? 'volume');
const SYNCS = ['Free', ...Array.from({ length: 39 }, (_, at) => `S${at + 1}`), 'Note'];
const CHANGED = { seam: {}, panel: null };

function blockOf(order: readonly string[] = ORDER): ShaperBlock {
  return {
    order: [...order],
    curves: KIND_IDS.map(() => ({ a: [null, null, null], b: [null, null, null] })),
    bank: Array.from({ length: 11 }, () => null),
  };
}

function viewOf(block: ShaperBlock = blockOf()): ShaperView {
  return {
    kinds: KIND_IDS.map((id, at) => ({ id, hasLaneB: LANE_B[at] ?? false })),
    block,
    playing: KIND_IDS.map((id) =>
      id === 'volume'
        ? [
            [RAMP, RAMP, RAMP],
            [FLAT, FLAT, FLAT],
          ]
        : [
            [FLAT, FLAT, FLAT],
            [FLAT, FLAT, FLAT],
          ],
    ),
    maxPoints: 64,
  };
}

/** Every control, as the panel would hold it. */
function paramsOf(values: Record<string, number> = {}): PanelParam[] {
  return everyDrawnId().map((id) => {
    const value = values[id] ?? 0;
    const toggle = id.endsWith('_on') || id === 'noise_mono' || id === 'reverb_clear';
    let choices: string[] = [];
    if (toggle) choices = ['Off', 'On'];
    else if (id.endsWith('_sync') && id !== 'bank_sync') choices = SYNCS;
    else if (id.endsWith('_bands')) choices = ['One Band', 'Three Bands'];
    else if (id.endsWith('_trigger')) choices = ['Song', 'MIDI', 'Audio'];
    return {
      id,
      name: id,
      labelKey: id,
      unit: '',
      min: 0,
      max: 100,
      default: 0,
      taper: 'linear',
      decimals: 1,
      choices,
      // The choices' catalogue keys (work/choices-i18n) are not in this fixture: English names.
      choiceKeys: [],
      value,
      travel: value / 100,
      readout: String(value),
      readoutFine: String(value),
      detent: null,
    };
  });
}

/** What `callBackend` answers, per command — a value, or a function of the arguments. */
let answers: Record<string, unknown> = {};
/** What `callBackendResult` answers, per command, in turn. */
let results: Record<string, unknown[]> = {};

function face(values: Record<string, number> = { volume_on: 1 }) {
  const onParam = vi.fn();
  const params = paramsOf(values);
  const view = render(<ShaperFace track="T1" device="D1" params={params} onParam={onParam} />);
  const indexOf = (id: string) => params.findIndex((param) => param.id === id);
  return { ...view, onParam, indexOf };
}

/** The `shaper_state_set` calls, their arguments. */
function writes(): { basedOn: ShaperBlock; block: ShaperBlock }[] {
  return vi
    .mocked(callBackendResult)
    .mock.calls.filter(([command]) => command === 'shaper_state_set')
    .map(([, args]) => args as unknown as { basedOn: ShaperBlock; block: ShaperBlock });
}

beforeEach(() => {
  answers = {
    shaper_state_get: viewOf(),
    shaper_curve_trace: (args: { points: ShaperPoint[] }) =>
      args.points.map((point) => point.y).concat([args.points[args.points.length - 1]?.y ?? 0]),
  };
  results = { shaper_state_set: [{ value: CHANGED }] };
  vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) => {
    const answer = answers[command];
    return Promise.resolve(
      typeof answer === 'function' ? (answer as (a: unknown) => unknown)(args) : answer,
    );
  });
  vi.mocked(callBackendResult).mockImplementation((command: string) => {
    const queue = results[command];
    const next = queue !== undefined && queue.length > 1 ? queue.shift() : queue?.[0];
    return Promise.resolve(next ?? {});
  });
  useCurveClipboard.setState({ points: null });
});

afterEach(() => {
  vi.clearAllMocks();
  vi.restoreAllMocks();
});

describe('the stack', () => {
  it('lists the eleven shapers in the chain’s order, the first one on wearing the playhead', async () => {
    face();
    const stack = await screen.findByTestId('shaper-stack');
    const rows = within(stack)
      .getAllByRole('listitem')
      .map((row) => row.getAttribute('data-testid'));
    expect(rows).toEqual(ORDER.map((kind) => `shaper-row-${kind}`));
    expect(screen.getByTestId('shaper-leading-volume')).toBeTruthy();
    expect(screen.getByTestId('shaper-pick-volume').getAttribute('aria-current')).toBe('true');
  });

  it('switches a shaper through the one door, and moves it in the chain as one undo step', async () => {
    const { onParam, indexOf } = face();
    fireEvent.click(await screen.findByTestId('shaper-on-pan'));
    expect(onParam).toHaveBeenCalledWith(indexOf('pan_on'), 1);
    fireEvent.click(screen.getByTestId('shaper-earlier-pitch'));
    await waitFor(() => {
      expect(writes()).toHaveLength(1);
    });
    expect(writes()[0]?.basedOn.order).toEqual(ORDER);
    expect(writes()[0]?.block.order.slice(0, 2)).toEqual(['pitch', 'time']);
  });

  it('cannot move the first earlier or the last later', async () => {
    face();
    const first = await screen.findByTestId(`shaper-earlier-${ORDER[0] ?? ''}`);
    expect((first as HTMLButtonElement).disabled).toBe(true);
    const last = screen.getByTestId(`shaper-later-${ORDER[ORDER.length - 1] ?? ''}`);
    expect((last as HTMLButtonElement).disabled).toBe(true);
  });
});

describe('the curve editor', () => {
  it('draws the curve from the engine’s own table — and nothing before the engine answers', async () => {
    answers.shaper_curve_trace = undefined;
    face();
    await screen.findByTestId('shaper-point-1');
    expect(screen.queryByTestId('shaper-trace')).toBeNull();
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('shaper_curve_trace', { points: RAMP, cells: 512 });
    });
    expect(screen.queryByTestId('shaper-trace')).toBeNull();
  });

  it('draws the table the engine answered', async () => {
    face();
    await waitFor(() => {
      expect(screen.getByTestId('shaper-trace').getAttribute('d')).toMatch(/^M0\.0,400\.0/);
    });
  });

  it('draws a dragged point as it moves, and writes it once, when it lets go', async () => {
    face();
    const graph = await screen.findByTestId('shaper-graph');
    vi.spyOn(graph, 'getBoundingClientRect').mockReturnValue({
      left: 0,
      top: 0,
      width: 100,
      height: 100,
      right: 100,
      bottom: 100,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    });
    const point = screen.getByTestId('shaper-point-1');
    fireEvent.pointerDown(point, { button: 0, clientX: 100, clientY: 0, pointerId: 1 });
    fireEvent.pointerMove(graph, { clientX: 100, clientY: 25, pointerId: 1 });
    fireEvent.pointerMove(graph, { clientX: 100, clientY: 50, pointerId: 1 });
    expect(writes(), 'nothing written while it moves').toHaveLength(0);
    expect(
      parseFloat(screen.getByTestId('shaper-point-1').style.top),
      'drawn where it is dragged',
    ).toBe(50);
    fireEvent.pointerUp(graph, { clientX: 100, clientY: 50, pointerId: 1 });
    await waitFor(() => {
      expect(writes()).toHaveLength(1);
    });
    expect(writes()[0]?.block.curves[0]?.a[0]).toEqual([p(0, 0), p(1, 0.5)]);
  });

  it('adds a point where the graph is pressed, on the grid, and writes it once', async () => {
    face();
    const graph = await screen.findByTestId('shaper-graph');
    vi.spyOn(graph, 'getBoundingClientRect').mockReturnValue({
      left: 0,
      top: 0,
      width: 100,
      height: 100,
      right: 100,
      bottom: 100,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    });
    fireEvent.pointerDown(graph, { button: 0, clientX: 26, clientY: 20, pointerId: 1 });
    fireEvent.pointerUp(graph, { clientX: 26, clientY: 20, pointerId: 1 });
    await waitFor(() => {
      expect(writes()).toHaveLength(1);
    });
    expect(writes()[0]?.block.curves[0]?.a[0]?.[1]).toMatchObject({ x: 0.25, y: 0.8 });
  });

  it('takes a point away on a double press, even with the pointer captured by the graph', async () => {
    const three = [p(0, 0), p(0.5, 1), p(1, 0)];
    const view = viewOf();
    view.playing[0] = [
      [three, three, three],
      [FLAT, FLAT, FLAT],
    ];
    answers.shaper_state_get = view;
    face();
    const point = await screen.findByTestId('shaper-point-1');
    const graph = screen.getByTestId('shaper-graph');
    fireEvent.pointerDown(point, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
    fireEvent.pointerUp(graph, { pointerId: 1 });
    // ⚠ The graph holds the pointer, so the double press lands on the graph itself.
    fireEvent.doubleClick(graph);
    await waitFor(() => {
      expect(writes()).toHaveLength(1);
    });
    expect(writes()[0]?.block.curves[0]?.a[0]).toEqual([p(0, 0), p(1, 0)]);
  });

  it('runs a tool as the device’s own edit, and writes its answer as one undo step', async () => {
    const flipped = [p(0, 1), p(1, 0)];
    results.shaper_curve_edit = [{ value: flipped }];
    face();
    fireEvent.click(await screen.findByTestId('shaper-tool-flip-level'));
    await waitFor(() => {
      expect(writes()).toHaveLength(1);
    });
    expect(callBackendResult).toHaveBeenCalledWith('shaper_curve_edit', {
      points: RAMP,
      edit: { tool: 'flipLevel' },
    });
    expect(writes()[0]?.block.curves[0]?.a[0]).toEqual(flipped);
  });

  it('says the device’s refusal where the producer is looking', async () => {
    results.shaper_curve_edit = [{ error: 'that would need more points than a curve holds' }];
    face();
    fireEvent.click(await screen.findByTestId('shaper-tool-triple'));
    expect((await screen.findByTestId('shaper-refusal')).textContent).toMatch(/more points/);
    expect(writes()).toHaveLength(0);
  });

  it('builds a write again on the block the shaper holds when it moved underneath', async () => {
    results.shaper_state_set = [{ value: { moved: true } }, { value: CHANGED }];
    face();
    await screen.findByTestId('shaper-tool-flip-time');
    const moved = blockOf([...ORDER].reverse());
    answers.shaper_state_get = viewOf(moved);
    results.shaper_curve_edit = [{ value: [p(0, 1), p(1, 0)] }];
    fireEvent.click(screen.getByTestId('shaper-tool-flip-time'));
    await waitFor(() => {
      expect(writes()).toHaveLength(2);
    });
    expect(writes()[1]?.basedOn.order).toEqual(moved.order);
    expect(writes()[1]?.block.order, 'the change carried onto the new block').toEqual(moved.order);
  });

  it('puts a quick shape on the shown curve as one undo step', async () => {
    face();
    await screen.findByTestId('shaper-quick');
    await act(async () => {
      fireEvent.click(screen.getByTestId('shaper-quick'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByRole('option', { name: /triangle/i }));
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(writes()).toHaveLength(1);
    });
    expect(writes()[0]?.block.curves[0]?.a[0]).toEqual([p(0, 0), p(0.5, 1), p(1, 0)]);
  });

  it('copies a curve and pastes it onto another shaper', async () => {
    face();
    fireEvent.click(await screen.findByTestId('shaper-copy'));
    fireEvent.click(screen.getByTestId('shaper-pick-pan'));
    fireEvent.click(screen.getByTestId('shaper-paste'));
    await waitFor(() => {
      expect(writes()).toHaveLength(1);
    });
    expect(writes()[0]?.block.curves[1]?.a[0]).toEqual(RAMP);
  });

  it('shows a band’s curve, and says when it plays the band below’s', async () => {
    face({ volume_on: 1, volume_bands: 1 });
    const band = await screen.findByTestId('shaper-band');
    fireEvent.click(within(band).getByTestId('shaper-band-1'));
    expect(await screen.findByTestId('shaper-follows')).toBeTruthy();
  });
});

describe('what the engine reports', () => {
  it('draws the playhead and the readings only once the engine has answered', async () => {
    face();
    await screen.findByTestId('shaper-point-1');
    expect(screen.queryByTestId('shaper-playhead')).toBeNull();
    expect(screen.queryByTestId('shaper-live')).toBeNull();
  });

  it('draws the playhead at the engine’s phase, and the device’s own readings', async () => {
    answers.device_readings = [0.25, 1, -0.5, 1_000, 1.5, 0.4, 1, 2];
    face();
    await waitFor(() => {
      expect(screen.getByTestId('shaper-playhead').getAttribute('x1')).toBe('250');
    });
    expect(screen.getByTestId('shaper-live-gain').textContent).toBe('0.0 dB');
    expect(screen.getByTestId('shaper-live-cutoff').textContent).toBe('1.00 kHz');
    expect(screen.getByTestId('shaper-live-pan').textContent).toBe('-50 %');
    expect(screen.getByTestId('shaper-live-slot').textContent).toBe('D♯');
    expect(screen.getByTestId('shaper-live-hit').getAttribute('data-state')).toBe('on');
  });

  it('draws no playhead on a shaper the engine does not report, and says whose it is', async () => {
    answers.device_readings = [0.25, 1, 0, 1_000, 1, 0, 0, -1];
    face();
    await screen.findByTestId('shaper-playhead');
    fireEvent.click(screen.getByTestId('shaper-pick-pan'));
    expect(screen.queryByTestId('shaper-playhead')).toBeNull();
    expect(screen.getByTestId('shaper-playhead-note')).toBeTruthy();
  });
});

describe('the details', () => {
  it('turns a knob through the one door the panel’s knobs use', async () => {
    const { onParam, indexOf } = face();
    await screen.findByTestId('shaper-stack');
    fireEvent.keyDown(screen.getByTestId('shaper-param-volume_depth'), { key: 'ArrowUp' });
    expect(onParam).toHaveBeenCalledWith(indexOf('volume_depth'), expect.any(Number));
  });

  it('taps the shown shaper’s cycle into a free rate', async () => {
    const { onParam, indexOf } = face({ volume_on: 1, volume_sync: 16 });
    let clock = 1_000;
    vi.spyOn(performance, 'now').mockImplementation(() => clock);
    fireEvent.click(await screen.findByTestId('shaper-tap'));
    clock = 1_500;
    fireEvent.click(screen.getByTestId('shaper-tap'));
    expect(onParam).toHaveBeenCalledWith(indexOf('volume_sync'), 0);
    expect(onParam).toHaveBeenCalledWith(indexOf('volume_rate'), 2);
    expect(screen.getByTestId('shaper-tapped')).toBeTruthy();
  });

  it('stores the shown curve in a bank slot, and lights the slot the engine loaded', async () => {
    answers.device_readings = [0, 1, 0, 1_000, 1, 0, 0, 3];
    face();
    fireEvent.click(await screen.findByTestId('shaper-tabs-bank'));
    fireEvent.click(screen.getByTestId('shaper-slot-store-3'));
    await waitFor(() => {
      expect(writes()).toHaveLength(1);
    });
    expect(writes()[0]?.block.bank[3]).toEqual({
      kind: 'volume',
      lane: 0,
      band: null,
      points: RAMP,
    });
    await waitFor(() => {
      expect(screen.getByTestId('shaper-slot-led-3').getAttribute('data-state')).toBe('on');
    });
  });

  it(
    'reaches every one of the 335 controls: the stack’s switches and each tab, for every kind',
    { timeout: SWEEP_TIMEOUT_MS },
    async () => {
      face();
      await screen.findByTestId('shaper-stack');
      const reached = new Set<string>();
      const all = new Set(everyDrawnId());
      const collect = () => {
        for (const element of document.querySelectorAll('[data-testid]')) {
          const id = element.getAttribute('data-testid') ?? '';
          const param = id.replace(/^shaper-param-/, '');
          if (id.startsWith('shaper-param-') && all.has(param)) reached.add(param);
          if (id.startsWith('shaper-on-')) reached.add(`${id.replace('shaper-on-', '')}_on`);
        }
      };
      for (const kind of KIND_IDS) {
        fireEvent.click(screen.getByTestId(`shaper-pick-${kind}`));
        for (const tab of ['timing', 'triggers', 'bands', 'follower', 'own', 'bank', 'device']) {
          fireEvent.click(screen.getByTestId(`shaper-tabs-${tab}`));
          collect();
        }
      }
      expect([...all].filter((id) => !reached.has(id))).toEqual([]);
    },
  );
});

describe('the fleet’s rules', () => {
  it('names every knob where it is seen, with its value visible, on every tab', async () => {
    face();
    await screen.findByTestId('shaper-stack');
    // ⚠ A chosen point brings its Bend knob into the toolbar: it is counted too.
    fireEvent.focus(screen.getByTestId('shaper-point-1'));
    expect(screen.getByTestId('shaper-tension')).toBeTruthy();
    let knobs = 0;
    for (const tab of ['timing', 'triggers', 'bands', 'follower', 'own', 'bank', 'device']) {
      fireEvent.click(screen.getByTestId(`shaper-tabs-${tab}`));
      for (const knob of document.querySelectorAll('.wavelyne-knob[role="slider"]')) {
        knobs += 1;
        // ⛔ TASK-679C: a cell of the look's grid; the chosen point's Bend knob, in the
        // drawing's own toolbar, keeps the face's own box.
        const cell = knob.closest('.wavelyne-look-cell, .wavelyne-shaper-knob');
        const name =
          cell?.querySelector('.wavelyne-look-name, .wavelyne-shaper-knob-name')?.textContent ??
          '';
        const value = cell?.querySelector('.wavelyne-knob-readout')?.textContent ?? '';
        expect(name, knob.getAttribute('aria-label') ?? '').not.toBe('');
        expect(name).toBe(knob.getAttribute('aria-label'));
        expect(value, `${name}: its value`).not.toBe('');
      }
    }
    expect(knobs).toBeGreaterThan(20);
  });

  it('wears the kit’s toggles, whose four looks the stylesheet holds', async () => {
    face();
    const on = await screen.findByTestId('shaper-on-volume');
    expect(on.className).toBe('wavelyne-kit-cap');
    expect(on.getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByTestId('shaper-on-pan').getAttribute('aria-pressed')).toBe('false');
    expect(screen.getByTestId('shaper-snap').getAttribute('aria-pressed')).toBe('true');
  });

  it('sets no cursor inline: the arrow, the hand and the meaningful ones come from stylesheets', async () => {
    const { container } = face();
    await screen.findByTestId('shaper-point-1');
    const inline = [...container.querySelectorAll('[style]')].filter((element) =>
      /cursor/i.test(element.getAttribute('style') ?? ''),
    );
    expect(inline).toEqual([]);
  });

  it('draws in the theme’s tokens only, so both themes hold', () => {
    const sheet = readFileSync(join(__dirname, 'shaper.css'), 'utf8').replace(
      /\/\*[\s\S]*?\*\//g,
      '',
    );
    expect(sheet.match(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/gi)).toBeNull();
    expect(sheet).not.toMatch(/:hover(?!:not\(:disabled\))/);
  });

  it('undoes and redoes through the project’s own history', async () => {
    act(() => {
      useProject.setState({
        summary: {
          ...(useProject.getState().summary ?? {}),
          canUndo: true,
          canRedo: true,
        } as never,
      });
    });
    face();
    fireEvent.click(await screen.findByTestId('shaper-undo'));
    await waitFor(() => {
      expect(callBackendResult).toHaveBeenCalledWith('project_undo', undefined);
    });
  });
});
