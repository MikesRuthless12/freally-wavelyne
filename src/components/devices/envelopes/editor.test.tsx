/**
 * ⛔⛔ **AN INSTRUMENT'S ENVELOPES, DRAWN BY HAND** — TASK-378, stage 2.
 *
 * ▶ What only the page can get wrong: **a drag sends nothing until it ends,
 * and then exactly one `device_draw_envelope`** — one undo step, never one per
 * pointermove; a keyboard edit, a typed number and *Reset* each send one too;
 * a starting shape is a CONTROL, through the panel's own `onParam`, and draws
 * nothing; and every number sent is one the backend takes (≤ 21 points, a
 * level in 0..1, a time within a minute). The shape itself — what it plays,
 * what the drawn block holds — is the backend's, gated in `wavelyne-app`.
 */

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { DevicePanelView } from '../../../bindings/DevicePanelView';
import type { EnvelopeTrace } from '../../../bindings/EnvelopeTrace';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { ShapeView } from '../../../bindings/ShapeView';
import { callBackendResult } from '../../../lib/backend';
import { resetSendLatestForTest } from '../../../lib/sendLatest';
import { panelParam } from '../../../test/devices';
import { drawDeviceEnvelope, useRack } from '../../../state/plugins';
import { DevicePanel } from '../DevicePanel';

import { EnvelopeEditor } from './EnvelopeEditor';
import { MAX_MS, MAX_POINTS } from './shape';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

// ⚠ The room and the seam are not what is under test; the draw's answer is.
vi.mock('../../../state/seam', () => ({ absorb: vi.fn() }));

const backend = vi.mocked(callBackendResult);

const KINDS = ['amp', 'filter', 'pitch', 'pan'] as const;
const SHAPES = ['Init', 'Pluck', 'Pad', 'Swell', 'Gate', 'Bounce', 'Drawn'];

/** One control, as the backend lists it: a selector's unit `choice`, a knob's `percent`, from 0. */
function param(id: string, value: number, choices: string[] = []): PanelParam {
  return panelParam(id, value, choices, {
    unit: choices.length > 0 ? 'choice' : 'percent',
    max: choices.length > 0 ? choices.length - 1 : 1,
    default: 0,
  });
}

/** A few unrelated controls first, so an index is never an envelope's place in a list of its own. */
function params(overrides: Record<string, number> = {}): PanelParam[] {
  const list = [param('engine', 0, ['VA', 'FM']), param('cutoff', 0.5)];
  for (const kind of KINDS) {
    const at = (field: string, fallback: number) => overrides[`env_${kind}_${field}`] ?? fallback;
    list.push(
      param(`env_${kind}_on`, at('on', kind === 'amp' ? 1 : 0), ['Off', 'On']),
      param(`env_${kind}_depth`, 1),
      param(`env_${kind}_shape_a`, at('shape_a', 0), SHAPES),
      param(`env_${kind}_shape_b`, at('shape_b', 0), SHAPES),
      param(`env_${kind}_morph`, at('morph', 0)),
      param(`env_${kind}_sync`, at('sync', 0), ['Off', 'On']),
    );
  }
  return list;
}

const point = (time: number, level: number) => ({
  time,
  level,
  tension: 0,
  bend: 'tension' as const,
});

/** Handscore's bypassed envelope, which `Init` plays: 0 / 5 / 0 / 200 / 0.7 / 300 ms. */
const INIT: ShapeView = {
  start: 0,
  points: [point(0, 0), point(5, 1), point(0, 1), point(200, 0.7), point(300, 0)],
  sustain: 3,
  loopStart: null,
  loopMode: 'off',
};

function traces(a: ShapeView = INIT): EnvelopeTrace[] {
  return KINDS.map((kind) => ({
    kind,
    on: kind === 'amp',
    seconds: 0.6,
    released: 0.4,
    levels: [0, 1, 0.7, 0],
    a,
    b: INIT,
  }));
}

function panel(overrides: Partial<DevicePanelView> = {}): DevicePanelView {
  return {
    id: 'dev-1',
    typeId: 'modelled_synth',
    name: 'Wavelyne Modelled Synth',
    whatItIs: 'front panel for the modelled synthesis engines',
    latencySamples: 0,
    latencyMs: 0,
    params: params(),
    face: { visual: 'envelope', width: 'wide', headline: 4 },
    curve: [],
    transfer: [],
    reductionDb: null,
    correlation: null,
    movedNotes: null,
    voiceOverflow: null,
    envelopes: traces(),
    ...overrides,
  };
}

/** The editor alone, with its two doors as spies. */
function editor(options: { a?: ShapeView; params?: PanelParam[] } = {}) {
  const onParam = vi.fn();
  const onDraw = vi.fn((_envelope: number, _side: number, _shape: ShapeView | null) =>
    Promise.resolve(),
  );
  render(
    <EnvelopeEditor
      name="Wavelyne Modelled Synth"
      traces={traces(options.a)}
      params={options.params ?? params()}
      onParam={onParam}
      onDraw={onDraw}
    />,
  );
  return { onParam, onDraw };
}

/** ⚠ jsdom lays nothing out: the curve is given the drawing's own size, one unit a pixel. */
function curve(kind = 'amp'): SVGSVGElement {
  const svg = screen.getByTestId(`envelope-curve-${kind}`) as unknown as SVGSVGElement;
  svg.getBoundingClientRect = () =>
    ({ left: 0, top: 0, right: 800, bottom: 220, width: 800, height: 220, x: 0, y: 0 }) as DOMRect;
  return svg;
}

/** The shape the `n`th draw sent. */
const sent = (onDraw: { mock: { calls: unknown[][] } }, n = 0): ShapeView =>
  (onDraw.mock.calls[n] as [number, number, ShapeView])[2];

describe('⛔ drawing an envelope by hand', () => {
  beforeEach(() => {
    backend.mockReset();
    resetSendLatestForTest();
    useRack.setState({ panel: undefined, panelFor: 'dev-1', refusal: undefined });
  });

  it('⛔⛔ a point drag previews without the backend, and its end sends ONE device_draw_envelope', async () => {
    const answer = panel({ name: 'answered' });
    backend.mockResolvedValue({ value: { seam: {}, panel: answer } });
    render(
      <DevicePanel
        panel={panel()}
        enabled
        onBypass={() => {}}
        onParam={() => {}}
        onDraw={(envelope, side, shape) =>
          drawDeviceEnvelope('track-1', 'dev-1', envelope, side, shape)
        }
      />,
    );
    curve();
    const held = screen.getByTestId('envelope-point-amp-3');
    const before = Number(held.getAttribute('cy'));
    fireEvent.pointerDown(held, { pointerId: 1, clientX: 300, clientY: 100 });
    // ⚠ Up 44 px of a 192 px field: 0.7 → 0.93, snapped to the nearest 0.05.
    fireEvent.pointerMove(held, { pointerId: 1, clientX: 300, clientY: 78 });
    fireEvent.pointerMove(held, { pointerId: 1, clientX: 300, clientY: 56 });
    expect(Number(screen.getByTestId('envelope-point-amp-3').getAttribute('cy'))).toBeLessThan(
      before,
    );
    expect(backend).not.toHaveBeenCalled();

    fireEvent.pointerUp(held, { pointerId: 1, clientX: 300, clientY: 56 });
    await waitFor(() => expect(backend).toHaveBeenCalledTimes(1));
    const [command, args] = backend.mock.calls[0] as [string, Record<string, unknown>];
    expect(command).toBe('device_draw_envelope');
    expect(args).toMatchObject({ track: 'track-1', device: 'dev-1', envelope: 0, side: 0 });
    const shape = args.shape as ShapeView;
    expect(shape.points[3]?.level).toBeCloseTo(0.95);
    expect(shape.points[3]?.time).toBe(200);
    // ⚠ Only the dragged point moved.
    expect(shape.points.filter((_, i) => i !== 3)).toEqual(INIT.points.filter((_, i) => i !== 3));
    // ⛔ The panel is the backend's answer, as a knob's is.
    await waitFor(() => expect(useRack.getState().panel).toEqual(answer));
  });

  it('⚠ a press that moved nothing chooses the point and sends nothing', () => {
    const { onDraw } = editor();
    curve();
    const held = screen.getByTestId('envelope-point-amp-1');
    fireEvent.pointerDown(held, { pointerId: 1, clientX: 30, clientY: 30 });
    fireEvent.pointerUp(held, { pointerId: 1, clientX: 30, clientY: 30 });
    expect(onDraw).not.toHaveBeenCalled();
    expect(held).toHaveAttribute('data-selected', 'true');
    expect(screen.getByTestId('envelope-fields')).toHaveTextContent('Point 2');
  });

  it('bends a segment by its diamond, and keeps it at the end', () => {
    const { onDraw } = editor();
    curve();
    const diamond = screen.getByTestId('envelope-bend-amp-3');
    fireEvent.pointerDown(diamond, { pointerId: 1, clientX: 300, clientY: 100 });
    fireEvent.pointerMove(diamond, { pointerId: 1, clientX: 300, clientY: 52 });
    expect(onDraw).not.toHaveBeenCalled();
    fireEvent.pointerUp(diamond, { pointerId: 1 });
    expect(onDraw).toHaveBeenCalledTimes(1);
    expect(sent(onDraw).points[3]?.tension).toBeCloseTo(0.5);
  });

  it('⛔ a keyboard nudge commits, one draw a key', async () => {
    const { onDraw } = editor();
    const svg = curve();
    svg.focus();
    // Tab from none chooses the first point; three more reach the held one.
    await userEvent.keyboard('{Tab}{Tab}{Tab}{Tab}');
    expect(screen.getByTestId('envelope-point-amp-3')).toHaveAttribute('data-selected', 'true');
    expect(onDraw).not.toHaveBeenCalled();
    await userEvent.keyboard('{ArrowUp}');
    expect(onDraw).toHaveBeenCalledTimes(1);
    expect(sent(onDraw).points[3]?.level).toBeCloseTo(0.75);
    await userEvent.keyboard('{ArrowRight}');
    expect(onDraw).toHaveBeenCalledTimes(2);
    expect(sent(onDraw, 1).points[3]?.time).toBe(210);
  });

  it('adds a point with Enter and takes it away with Delete', async () => {
    const { onDraw } = editor();
    curve().focus();
    await userEvent.keyboard('{Tab}{Tab}{Tab}{Tab}{Enter}');
    expect(sent(onDraw).points).toHaveLength(6);
    await userEvent.keyboard('{Delete}');
    expect(onDraw).toHaveBeenCalledTimes(2);
  });

  it('⛔ Reset sends no shape: the drawing goes and the control is back at Init', async () => {
    const { onDraw } = editor();
    await userEvent.click(screen.getByTestId('envelope-tab-filter'));
    await userEvent.click(screen.getByTestId('envelope-side-b'));
    await userEvent.click(screen.getByTestId('envelope-reset'));
    expect(onDraw).toHaveBeenCalledWith(1, 1, null);
  });

  it('⛔ a starting shape is the Shape control, through onParam — and draws nothing', async () => {
    const list = params();
    const { onParam, onDraw } = editor({ params: list });
    await userEvent.selectOptions(screen.getByTestId('envelope-start'), 'pad');
    const shapeA = list.findIndex((each) => each.id === 'env_amp_shape_a');
    expect(onParam).toHaveBeenCalledWith(shapeA, SHAPES.indexOf('Pad'));
    await userEvent.click(screen.getByTestId('envelope-tab-pitch'));
    await userEvent.click(screen.getByTestId('envelope-side-b'));
    await userEvent.selectOptions(screen.getByTestId('envelope-start'), 'bounce');
    const pitchB = list.findIndex((each) => each.id === 'env_pitch_shape_b');
    expect(onParam).toHaveBeenLastCalledWith(pitchB, SHAPES.indexOf('Bounce'));
    expect(onDraw).not.toHaveBeenCalled();
  });

  it('switches an envelope on through its own control', async () => {
    const list = params();
    const { onParam } = editor({ params: list });
    await userEvent.click(screen.getByTestId('envelope-on-filter'));
    expect(onParam).toHaveBeenCalledWith(
      list.findIndex((each) => each.id === 'env_filter_on'),
      1,
    );
  });

  it('⛔ holds a drag up past the top at level 1, and right past a minute at 60 000 ms', () => {
    const { onDraw } = editor();
    curve();
    const held = screen.getByTestId('envelope-point-amp-3');
    fireEvent.pointerDown(held, { pointerId: 1, clientX: 300, clientY: 100 });
    fireEvent.pointerMove(held, { pointerId: 1, clientX: 900_000, clientY: -90_000 });
    fireEvent.pointerUp(held, { pointerId: 1 });
    expect(onDraw).toHaveBeenCalledTimes(1);
    expect(sent(onDraw).points[3]).toMatchObject({ level: 1, time: MAX_MS });
  });

  it('⛔ adds no 22nd point, from the pointer or the keyboard', async () => {
    const full: ShapeView = {
      ...INIT,
      points: Array.from({ length: MAX_POINTS }, (_, i) => point(10, i % 2)),
    };
    const { onDraw } = editor({ a: full });
    const svg = curve();
    fireEvent.doubleClick(svg, { clientX: 400, clientY: 100 });
    svg.focus();
    await userEvent.keyboard('{Tab}{Enter}');
    expect(onDraw).not.toHaveBeenCalled();
  });

  it('adds a point where the field is double-clicked, and chooses it', () => {
    const { onDraw } = editor();
    fireEvent.doubleClick(curve(), { clientX: 400, clientY: 110 });
    expect(onDraw).toHaveBeenCalledTimes(1);
    expect(sent(onDraw).points).toHaveLength(6);
    expect(screen.getByTestId('envelope-fields')).toHaveTextContent('Point');
  });

  it('⛔ holds a typed level to 0..100 %, and sends nothing for a field left as it was', async () => {
    const { onDraw } = editor();
    fireEvent.pointerDown(screen.getByTestId('envelope-point-amp-3'), { pointerId: 1 });
    fireEvent.pointerUp(screen.getByTestId('envelope-point-amp-3'), { pointerId: 1 });
    const level = screen.getByTestId('envelope-level');
    expect(level).toHaveValue(70);
    await userEvent.click(level);
    await userEvent.tab();
    expect(onDraw).not.toHaveBeenCalled();
    await userEvent.clear(screen.getByTestId('envelope-level'));
    await userEvent.type(screen.getByTestId('envelope-level'), '150{Enter}');
    expect(onDraw).toHaveBeenCalledTimes(1);
    expect(sent(onDraw).points[3]?.level).toBe(1);
  });

  it('⛔ shows a tempo-locked envelope’s times in beats, and sends milliseconds', async () => {
    const { onDraw } = editor({ params: params({ env_amp_sync: 1 }) });
    fireEvent.pointerDown(screen.getByTestId('envelope-point-amp-3'), { pointerId: 1 });
    fireEvent.pointerUp(screen.getByTestId('envelope-point-amp-3'), { pointerId: 1 });
    const fields = screen.getByTestId('envelope-fields');
    expect(screen.getByTestId('envelope-time')).toHaveValue(0.4);
    expect(within(fields).getByText('beats')).toBeInTheDocument();
    await userEvent.clear(screen.getByTestId('envelope-time'));
    await userEvent.type(screen.getByTestId('envelope-time'), '1{Enter}');
    expect(sent(onDraw).points[3]?.time).toBe(500);
  });

  it('shows milliseconds when the tempo lock is off', () => {
    editor();
    fireEvent.pointerDown(screen.getByTestId('envelope-point-amp-3'), { pointerId: 1 });
    fireEvent.pointerUp(screen.getByTestId('envelope-point-amp-3'), { pointerId: 1 });
    expect(screen.getByTestId('envelope-time')).toHaveValue(200);
    expect(within(screen.getByTestId('envelope-fields')).getByText('ms')).toBeInTheDocument();
  });

  it('loops back and forth from a point it chooses, before the held one', async () => {
    const { onDraw } = editor();
    await userEvent.selectOptions(screen.getByTestId('envelope-loop-mode'), 'pingPong');
    expect(sent(onDraw)).toMatchObject({ loopMode: 'pingPong', sustain: 3, loopStart: 1 });
  });

  it('⛔ the segments say which envelope and which side are chosen, as toggles', async () => {
    editor();
    expect(screen.getByTestId('envelope-tab-amp')).toHaveAttribute('aria-pressed', 'true');
    // ⛔ THE LAYOUT PASS (TASK-437I): A and B are a segmented switch, its radios checked.
    expect(screen.getByTestId('envelope-side-a')).toHaveAttribute('aria-checked', 'true');
    await userEvent.click(screen.getByTestId('envelope-tab-pan'));
    await userEvent.click(screen.getByTestId('envelope-side-b'));
    expect(screen.getByTestId('envelope-tab-amp')).toHaveAttribute('aria-pressed', 'false');
    expect(screen.getByTestId('envelope-tab-pan')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByTestId('envelope-side-b')).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByTestId('envelope-side-a')).toHaveAttribute('aria-checked', 'false');
    expect(screen.getByTestId('envelope-curve-pan')).toBeInTheDocument();
  });

  it('shows what a draw sent until the answer is in', async () => {
    let answer: () => void = () => {};
    const onDraw = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          answer = resolve;
        }),
    );
    render(
      <EnvelopeEditor
        name="Wavelyne Modelled Synth"
        traces={traces()}
        params={params()}
        onParam={() => {}}
        onDraw={onDraw}
      />,
    );
    curve().focus();
    await userEvent.keyboard('{Tab}{Tab}{Tab}{Tab}{ArrowUp}');
    const lifted = Number(screen.getByTestId('envelope-point-amp-3').getAttribute('cy'));
    expect(lifted).toBeLessThan(71.6);
    // ⚠ The answer — here, nothing changed in the traces — is what shows after.
    await act(async () => {
      answer();
      await Promise.resolve();
    });
    await waitFor(() =>
      expect(Number(screen.getByTestId('envelope-point-amp-3').getAttribute('cy'))).toBeCloseTo(
        71.6,
      ),
    );
  });

  it('is drawn under a Crucible’s face only where a draw can be kept', () => {
    const { rerender } = render(
      <DevicePanel panel={panel()} enabled onBypass={() => {}} onParam={() => {}} />,
    );
    expect(screen.queryByTestId('envelope-editor')).toBeNull();
    rerender(
      <DevicePanel
        panel={panel()}
        enabled
        onBypass={() => {}}
        onParam={() => {}}
        onDraw={() => Promise.resolve()}
      />,
    );
    expect(screen.getByTestId('envelope-editor')).toBeInTheDocument();
    // ⚠ A device whose face is not `envelope` carries no `envelopes` at all.
    const effect = panel({ typeId: 'channel_strip' });
    delete effect.envelopes;
    rerender(
      <DevicePanel
        panel={effect}
        enabled
        onBypass={() => {}}
        onParam={() => {}}
        onDraw={() => Promise.resolve()}
      />,
    );
    expect(screen.queryByTestId('envelope-editor')).toBeNull();
  });

  it('⛔ says a recipe leaves the drawing out, only when the panel says it does', async () => {
    const recipe = {
      load: () => Promise.resolve('wavelyne:1:modelled_synth:AA'),
      onPreview: vi.fn(),
      onApply: vi.fn(),
    };
    const { rerender } = render(
      <DevicePanel
        panel={panel({ recipeLeavesOut: 'drawnEnvelope' })}
        enabled
        onBypass={() => {}}
        onParam={() => {}}
        recipe={recipe}
      />,
    );
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    expect(screen.getByTestId('device-recipe-leaves-out')).toHaveTextContent(
      'A hand-drawn envelope shape travels in the project, not in this line.',
    );
    rerender(
      <DevicePanel
        panel={panel()}
        enabled
        onBypass={() => {}}
        onParam={() => {}}
        recipe={recipe}
      />,
    );
    expect(screen.queryByTestId('device-recipe-leaves-out')).toBeNull();
  });

  it('⛔ shows a refused draw in the backend’s words on the rack, and a later one that lands takes it away', async () => {
    backend.mockResolvedValueOnce({ error: 'that shape is out of bounds' });
    await drawDeviceEnvelope('track-1', 'dev-1', 0, 0, INIT);
    expect(useRack.getState().refusal).toBe('that shape is out of bounds');
    backend.mockResolvedValueOnce({ value: { seam: {}, panel: panel() } });
    await drawDeviceEnvelope('track-1', 'dev-1', 0, 0, INIT);
    expect(useRack.getState().refusal).toBeUndefined();
  });
});

/**
 * ⛔⛔ **THE ENVELOPE EDITOR'S BAR, LAID OUT** — THE LAYOUT PASS, TASK-437I:
 * *Reset* and the zoom's − and + are small named icons, A and B a segmented
 * switch. ⛔ The curve, its points and every knob are untouched.
 */
describe('the envelope editor’s bar, laid out (TASK-437I)', () => {
  it('⛔ draws Reset and the zoom as named icons, and A/B as a segmented switch', async () => {
    editor();
    for (const id of ['envelope-reset', 'envelope-zoom-out', 'envelope-zoom-in']) {
      expect(screen.getByTestId(id), id).toHaveClass('wavelyne-kit-cap');
    }
    expect(screen.getByTestId('envelope-reset')).toHaveAccessibleName('Reset');
    expect(screen.getByTestId('envelope-zoom-in')).toHaveAccessibleName('Zoom in');
    expect(screen.getByTestId('envelope-zoom-out')).toHaveAccessibleName('Zoom out');
    expect(screen.getByTestId('envelope-side-a')).toHaveAttribute('role', 'radio');
    await userEvent.click(screen.getByTestId('envelope-zoom-in'));
    expect(screen.getByTestId('envelope-zoom-out')).toBeEnabled();
    expect(
      screen.getByTestId('envelope-editor').querySelectorAll('.wavelyne-hard-button'),
    ).toHaveLength(0);
  });
});
