/**
 * ⛔ **The automation lane's four tools and its handles** — TASK-058, FR-021.
 *
 * ⚠ The geometry is arithmetic and is asserted directly; the panel is what a
 * producer presses, and Trap 8 says that is the half that matters.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { AutomationPoint } from '../../../bindings/AutomationPoint';
import type { EditorView } from '../../../bindings/EditorView';
import { tickToX as rollTickToX, xToTick as rollXToTick } from '../pianoroll/layout';
import { AutomationPanel } from './AutomationPanel';
import {
  applyTool,
  pointAt,
  tickToX,
  tracedTick,
  valueToY,
  xToTick,
  yToValue,
  type AutoLayout,
} from './layout';
import { resetEditorForTest, useEditor } from '../../../state/editor';

const sent: unknown[] = [];

vi.mock('../../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    if (name === 'editor_edit') sent.push(args.edit);
    // ⚠ Answered with nothing, so the store does not re-read the view and
    // replace the one this test set up. What is asserted is what was SENT.
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

const PPQ = 960;
// ⚠ A thousand pixels across four beats, which is what the roll would be at
// this zoom — the lane's axis IS the roll's now.
const LAYOUT: AutoLayout = {
  scrollTicks: 0,
  pixelsPerTick: 1_000 / (PPQ * 4),
  width: 1_000,
  height: 100,
};

function point(tick: number, value: number, curve = 0): AutomationPoint {
  return { tick, value, curve };
}

function open(over: Partial<EditorView> = {}): void {
  useEditor.setState({
    view: {
      clip: 'clip-1',
      sourceId: 'pattern-1',
      name: 'Verse',
      lengthTicks: PPQ * 4,
      windowStartTick: 0,
      windowLengthTicks: PPQ * 4,
      looping: false,
      resolved: [],
      ppq: PPQ,
      scale: { root: 0, kind: 'chromatic' },
      notes: [],
      ccLanes: [],
      truncated: false,
      track: 'track-1',
      drumKit: false,
      drumLanes: [],
      automation: [],
      automationMode: 'read',
      katas: [],
      ...over,
    },
    selection: [],
    problem: undefined,
  });
}

/** A surface that reports a real size — jsdom lays nothing out. */
function sized(element: HTMLElement): HTMLElement {
  element.getBoundingClientRect = () =>
    ({
      left: 0,
      top: 0,
      width: LAYOUT.width,
      height: LAYOUT.height,
      right: LAYOUT.width,
      bottom: LAYOUT.height,
      x: 0,
      y: 0,
    }) as DOMRect;
  return element;
}

describe("the lane's timeline", () => {
  it('⛔ is the piano roll axis, not one of its own', () => {
    // ⛔ **A lane under a roll shares its timeline or it is lying.** The lane
    // used to stretch the whole clip across its width and hardcode a scroll of
    // zero, so it agreed with the notes above it only until somebody scrolled
    // or zoomed — and an automation point sitting under the wrong note is worse
    // than no lane at all. Found by the Phase Gate 5 review.
    const axis = { scrollTicks: PPQ, pixelsPerTick: 0.5 };
    expect(tickToX(PPQ * 2, axis)).toBe(rollTickToX(PPQ * 2, axis));
    expect(xToTick(120, axis)).toBe(rollXToTick(120, axis));
  });

  it('⚠ moves with the scroll rather than ignoring it', () => {
    // ⚠ The property that hardcoding zero broke: scrolling a beat must move
    // the drawing a beat.
    const still = { scrollTicks: 0, pixelsPerTick: 0.5 };
    const scrolled = { scrollTicks: PPQ, pixelsPerTick: 0.5 };
    expect(tickToX(PPQ * 2, scrolled)).toBe(tickToX(PPQ * 2, still) - PPQ * 0.5);
  });
});

describe("the lane's geometry", () => {
  it('round-trips a tick through the pixel it came from', () => {
    for (const tick of [0, 960, 3840]) {
      expect(xToTick(tickToX(tick, LAYOUT), LAYOUT)).toBeCloseTo(tick, 4);
    }
  });

  it('⚠ puts 1.0 at the TOP and 0.0 at the bottom', () => {
    // ⚠ The one convention that reads backwards if it is wrong: a fader drawn
    // upside down is a curve that ducks when a producer meant to lift.
    expect(valueToY(1, LAYOUT)).toBeLessThan(valueToY(0, LAYOUT));
    expect(yToValue(valueToY(0.75, LAYOUT), LAYOUT)).toBeCloseTo(0.75, 3);
  });

  it('⛔ grabs the nearest point in BOTH directions', () => {
    // ⛔ A lane is short and a curve can double back, so a horizontal-only
    // test grabs the wrong point whenever two sit near the same tick.
    //
    // ⚠ **Two points at the SAME tick**, which is legal — it is how a step is
    // written. An earlier version of this test put them ten pixels apart and
    // went GREEN with the vertical term removed, because the horizontal alone
    // still told them apart. At one tick it cannot: only the value can.
    const points = [point(960, 0.9), point(960, 0.1)];
    const x = tickToX(960, LAYOUT);
    expect(pointAt(points, x, valueToY(0.9, LAYOUT), LAYOUT)).toBe(0);
    expect(pointAt(points, x, valueToY(0.1, LAYOUT), LAYOUT)).toBe(1);
    expect(pointAt(points, 500, 50, LAYOUT)).toBeUndefined();
  });

  it('quantises a traced tick so a slow sweep does not write per pixel', () => {
    expect(tracedTick(37)).toBe(30);
    expect(tracedTick(-5)).toBe(0);
  });
});

describe('the four tools', () => {
  const from = { tick: 0, value: 0 };
  const to = { tick: 960, value: 1 };

  it('⛔ draw leaves what the pointer traced', () => {
    const traced = new Map([
      [0, 0],
      [480, 0.5],
      [960, 1],
    ]);
    const made = applyTool([], 'draw', traced, from, to, 240, 0);
    expect(made.map((each) => each.tick)).toEqual([0, 480, 960]);
    expect(made.map((each) => each.value)).toEqual([0, 0.5, 1]);
  });

  it('⛔ steps writes one flat point per grid step, anchored to the GRID', () => {
    // ⛔ Anchored to the grid rather than to where the press landed, so two
    // sweeps over the same bars leave points at the same ticks.
    const made = applyTool([], 'pencil', new Map(), { tick: 130, value: 0 }, to, 240, 0);
    expect(made.map((each) => each.tick)).toEqual([0, 240, 480, 720, 960]);
    expect(made.every((each) => each.value === 1)).toBe(true);
  });

  it('line leaves two points and nothing between them', () => {
    const made = applyTool([], 'line', new Map(), from, to, 240, 0);
    expect(made).toEqual([point(0, 0), point(960, 1)]);
  });

  it('⛔ curve bends the FIRST point, which is the one the segment leaves', () => {
    // ⛔ Bending the arriving point instead would make the last point's handle
    // do nothing, and a control that does nothing is one a producer keeps
    // pulling.
    const made = applyTool([], 'curve', new Map(), from, to, 240, 1.5);
    expect(made[0]?.curve).toBe(1.5);
    expect(made[1]?.curve).toBe(0);
  });

  it('⛔ replaces what the gesture covered rather than crossing it', () => {
    // ⛔ Drawing over a curve must leave the new shape, not the old one with the
    // new one laid across it.
    const existing = [point(0, 0.2), point(480, 0.2), point(2000, 0.9)];
    const made = applyTool([], 'line', new Map(), from, to, 240, 0);
    expect(made.map((each) => each.tick)).toEqual([0, 960]);

    const kept = applyTool(existing, 'line', new Map(), from, to, 240, 0);
    expect(kept.map((each) => each.tick)).toEqual([0, 960, 2000]);
  });

  it('always answers in tick order', () => {
    const made = applyTool([], 'line', new Map(), to, from, 240, 0);
    expect(made.map((each) => each.tick)).toEqual([0, 960]);
  });
});

describe('the automation panel', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  it('⛔ commits a drawn sweep as ONE operation', () => {
    // ⛔ FR-021: one press of undo, however many points the pointer laid down.
    open();
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.pointerDown(surface, { button: 0, clientX: 0, clientY: 100 });
    fireEvent.pointerMove(surface, { clientX: 250, clientY: 50 });
    fireEvent.pointerMove(surface, { clientX: 500, clientY: 0 });
    fireEvent.pointerUp(surface, { clientX: 500, clientY: 0 });

    expect(sent).toHaveLength(1);
    const first = sent[0] as { do: string; track: string; points: AutomationPoint[] };
    expect(first.do).toBe('setAutomation');
    expect(first.track).toBe('track-1');
    expect(first.points.length).toBeGreaterThan(1);
  });

  it('⚠ a cancelled sweep changes nothing', () => {
    open();
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.pointerDown(surface, { button: 0, clientX: 0, clientY: 100 });
    fireEvent.pointerMove(surface, { clientX: 250, clientY: 50 });
    fireEvent.pointerCancel(surface);
    expect(sent).toEqual([]);
  });

  it('⛔ a curve-tool press ON a point moves only its handle', () => {
    // ⛔ The point stays where it is and only its bend changes. Moving it as
    // well would make one gesture do two things.
    open({
      automation: [
        { target: { on: 'volume' }, points: [point(0, 0.5), point(960, 1)], stamps: [] },
      ],
    });
    render(<AutomationPanel />);
    fireEvent.click(screen.getByTestId('auto-tool-curve'));
    const surface = sized(screen.getByTestId('auto-surface'));
    const x = tickToX(0, LAYOUT);
    const y = valueToY(0.5, LAYOUT);
    fireEvent.pointerDown(surface, { button: 0, clientX: x, clientY: y });
    fireEvent.pointerUp(surface, { clientX: x, clientY: y - 50 });

    const first = sent[0] as { points: AutomationPoint[] };
    expect(first.points[0]?.tick).toBe(0);
    expect(first.points[0]?.value).toBe(0.5);
    expect(first.points[0]?.curve).toBeGreaterThan(0);
    expect(first.points[1]).toEqual(point(960, 1));
  });

  it('sets the automation mode on the track', () => {
    open();
    render(<AutomationPanel />);
    fireEvent.change(screen.getByTestId('auto-mode'), { target: { value: 'latch' } });
    expect(sent).toEqual([{ do: 'setAutomationMode', track: 'track-1', mode: 'latch' }]);
  });

  it('⛔ erases the curve, which is different from flattening it', () => {
    // ⛔ A parameter with no lane is NOT automated; a lane of zeros is automated
    // to silence. Erasing must do the first.
    open({ automation: [{ target: { on: 'volume' }, points: [point(0, 0.5)], stamps: [] }] });
    render(<AutomationPanel />);
    fireEvent.click(screen.getByTestId('auto-clear'));
    expect(sent).toEqual([{ do: 'removeAutomation', track: 'track-1', target: { on: 'volume' } }]);
  });

  it('⚠ cannot erase a curve that is not there', () => {
    open();
    render(<AutomationPanel />);
    expect(screen.getByTestId('auto-clear')).toBeDisabled();
  });

  it('draws the parameter the picker names', () => {
    open();
    render(<AutomationPanel />);
    fireEvent.change(screen.getByTestId('auto-target'), { target: { value: 'pan' } });
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.pointerDown(surface, { button: 0, clientX: 0, clientY: 100 });
    fireEvent.pointerUp(surface, { clientX: 500, clientY: 0 });
    const first = sent[0] as { target: { on: string } };
    expect(first.target).toEqual({ on: 'pan' });
  });
});

describe('Kata', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  it('⛔ saves the drawn curve as a named shape', () => {
    // ⛔ § F-12's *"Save as Kata…"*. Trap 8: the model, the reference and the
    // detach are all built, and this is the only assertion that a producer can
    // make one.
    open({ automation: [{ target: { on: 'volume' }, points: [point(0, 0.5)], stamps: [] }] });
    render(<AutomationPanel />);
    fireEvent.click(screen.getByTestId('kata-save'));
    const first = sent[0] as { do: string; fromTick: number; toTick: number };
    expect(first.do).toBe('saveKata');
    expect(first.fromTick).toBe(0);
    expect(first.toTick).toBe(PPQ * 4);
  });

  it('⚠ cannot save a shape from a lane with nothing drawn on it', () => {
    open();
    render(<AutomationPanel />);
    expect(screen.getByTestId('kata-save')).toBeDisabled();
  });

  it('⛔ stamps a shape by its ID, never by its points', () => {
    // ⛔ § F-12: *"Never make stamps copies."* The wire carries an id.
    open({ katas: [{ id: 'kata-1', name: 'Swell', lengthBeats: 4, stamps: 0 }] });
    render(<AutomationPanel />);
    fireEvent.change(screen.getByTestId('kata-picker'), { target: { value: 'kata-1' } });
    const first = sent[0] as { do: string; stamp: { kata: string; seed: number } };
    expect(first.do).toBe('stampKata');
    expect(first.stamp.kata).toBe('kata-1');
    expect(Number.isInteger(first.stamp.seed)).toBe(true);
  });

  it('⛔ gives each stamp its OWN seed, stored with it', () => {
    // ⛔ § F-12: *"the same project always renders the same automation."* A
    // seed picked at render time would give a mix that changed every open.
    open({ katas: [{ id: 'kata-1', name: 'Swell', lengthBeats: 4, stamps: 0 }] });
    render(<AutomationPanel />);
    fireEvent.change(screen.getByTestId('kata-picker'), { target: { value: 'kata-1' } });
    fireEvent.change(screen.getByTestId('kata-picker'), { target: { value: 'kata-1' } });
    const seeds = sent.map((each) => (each as { stamp: { seed: number } }).stamp.seed);
    expect(seeds).toHaveLength(2);
    expect(seeds[0]).not.toBe(seeds[1]);
  });

  it('⛔ detaches the stamps on a lane', () => {
    open({
      automation: [
        {
          target: { on: 'volume' },
          points: [],
          stamps: [
            {
              kata: 'kata-1',
              startTick: 0,
              lengthTicks: 3840,
              amount: 1,
              offset: 0,
              variance: 0,
              seed: 1,
            },
          ],
        },
      ],
    });
    render(<AutomationPanel />);
    fireEvent.click(screen.getByTestId('kata-detach'));
    expect(sent).toEqual([{ do: 'detachStamps', track: 'track-1', target: { on: 'volume' } }]);
  });

  it('⚠ cannot detach a lane with no stamps on it', () => {
    open();
    render(<AutomationPanel />);
    expect(screen.getByTestId('kata-detach')).toBeDisabled();
  });
});
