/**
 * ⛔ **The automation lane's four tools and its handles** — TASK-058, FR-021.
 *
 * ⚠ The geometry is arithmetic and is asserted directly; the panel is what a
 * producer presses, and Trap 8 says that is the half that matters.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { AutomationPoint } from '../../../bindings/AutomationPoint';
import type { EditorView } from '../../../bindings/EditorView';
import { tickToX as rollTickToX, xToTick as rollXToTick } from '../pianoroll/layout';
import { tracedTick } from '../ticks';
import { DrumGrid } from '../drumgrid/DrumGrid';
import { AutomationPanel } from './AutomationPanel';
import {
  applyTool,
  pointAt,
  tickToX,
  valueToY,
  xToTick,
  yToValue,
  type AutoLayout,
} from './layout';
import { resetEditorForTest, useEditor } from '../../../state/editor';

import { emptyClip } from '../../../test/editor';
import '../../../i18n';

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
      ...emptyClip({
        clip: 'clip-1',
        sourceId: 'pattern-1',
        name: 'Verse',
        lengthTicks: PPQ * 4,
        windowLengthTicks: PPQ * 4,
        resolved: [],
        ppq: PPQ,
        track: 'track-1',
        automation: [],
        automationMode: 'read',
        katas: [],
      }),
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

/**
 * ⛔⛔ **CRA3 — THE LANE IS THE TRACK'S, ON THE TIMELINE; THE ROLL IS THE
 * PATTERN'S.** A clip at bar 9 put the point a producer drew over it at bar 1,
 * the resolved curve was stretched over the pattern rather than the clip, Kata
 * saved and stamped the pattern's span at bar 1, and under the drum grid the
 * lane followed the HIDDEN roll's scroll.
 */
describe('⛔ CRA3 — the lane under a clip that is not at bar 1', () => {
  const BAR = PPQ * 4;
  const AT_BAR_9 = BAR * 8;

  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  it('⛔ a point drawn over the clip lands where the clip is on the timeline', () => {
    open({ clipStartTick: AT_BAR_9, windowStartTick: 0 });
    useEditor.setState({ scrollTicks: 0, pixelsPerTick: LAYOUT.pixelsPerTick });
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.click(screen.getByTestId('auto-tool-line'));
    // A line from the clip's first beat to its third.
    fireEvent.pointerDown(surface, { button: 0, clientX: tickToX(0, LAYOUT), clientY: 50 });
    fireEvent.pointerUp(surface, { clientX: tickToX(PPQ * 2, LAYOUT), clientY: 50 });

    const first = sent[0] as { points: AutomationPoint[] };
    expect(first.points.map((each) => each.tick)).toEqual([AT_BAR_9, AT_BAR_9 + PPQ * 2]);
  });

  it('⛔ a trimmed clip measures from where its window begins', () => {
    // The clip starts at bar 9 and plays its pattern from beat 2.
    open({ clipStartTick: AT_BAR_9, windowStartTick: PPQ });
    useEditor.setState({ scrollTicks: 0, pixelsPerTick: LAYOUT.pixelsPerTick });
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.click(screen.getByTestId('auto-tool-line'));
    fireEvent.pointerDown(surface, { button: 0, clientX: tickToX(PPQ, LAYOUT), clientY: 50 });
    fireEvent.pointerUp(surface, { clientX: tickToX(PPQ * 2, LAYOUT), clientY: 50 });
    const first = sent[0] as { points: AutomationPoint[] };
    expect(first.points.map((each) => each.tick)).toEqual([AT_BAR_9, AT_BAR_9 + PPQ]);
  });

  it('⛔ an existing point is grabbed where it is drawn, and kept where it is', () => {
    open({
      clipStartTick: AT_BAR_9,
      automation: [
        {
          target: { on: 'volume' },
          points: [point(AT_BAR_9 + 960, 0.5), point(AT_BAR_9 + 1_920, 1)],
          stamps: [],
        },
      ],
    });
    useEditor.setState({ scrollTicks: 0, pixelsPerTick: LAYOUT.pixelsPerTick });
    render(<AutomationPanel />);
    fireEvent.click(screen.getByTestId('auto-tool-curve'));
    const surface = sized(screen.getByTestId('auto-surface'));
    // ⚠ On the ROLL's axis the first point is at source tick 960.
    const x = tickToX(960, LAYOUT);
    const y = valueToY(0.5, LAYOUT);
    fireEvent.pointerDown(surface, { button: 0, clientX: x, clientY: y });
    fireEvent.pointerUp(surface, { clientX: x, clientY: y - 50 });
    const first = sent[0] as { points: AutomationPoint[] };
    expect(first.points[0]?.tick).toBe(AT_BAR_9 + 960);
    expect(first.points[0]?.curve).toBeGreaterThan(0);
    expect(first.points[1]).toEqual(point(AT_BAR_9 + 1_920, 1));
  });

  it('⛔ Kata saves and stamps the span the CLIP covers on the timeline', () => {
    open({
      clipStartTick: AT_BAR_9,
      windowLengthTicks: BAR * 2,
      automation: [{ target: { on: 'volume' }, points: [point(AT_BAR_9, 0.5)], stamps: [] }],
      katas: [{ id: 'kata-1', name: 'Swell', lengthBeats: 4, stamps: 0 }],
    });
    render(<AutomationPanel />);
    fireEvent.click(screen.getByTestId('kata-save'));
    fireEvent.change(screen.getByTestId('kata-picker'), { target: { value: 'kata-1' } });
    const saved = sent[0] as { fromTick: number; toTick: number; lengthBeats: number };
    expect([saved.fromTick, saved.toTick]).toEqual([AT_BAR_9, AT_BAR_9 + BAR * 2]);
    expect(saved.lengthBeats).toBe(8);
    const stamped = sent[1] as { stamp: { startTick: number; lengthTicks: number } };
    expect([stamped.stamp.startTick, stamped.stamp.lengthTicks]).toEqual([AT_BAR_9, BAR * 2]);
  });

  it('⛔ under the drum grid it fits the pattern and ignores the hidden roll', () => {
    open({ clipStartTick: AT_BAR_9 });
    // ⚠ The roll behind the grid was left scrolled far to the right.
    useEditor.setState({ scrollTicks: PPQ * 100, pixelsPerTick: 1 });
    render(<AutomationPanel axis="fit" />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.click(screen.getByTestId('auto-tool-line'));
    // The whole pattern (one bar) is across the 1 000-pixel lane.
    fireEvent.pointerDown(surface, { button: 0, clientX: 0, clientY: 50 });
    fireEvent.pointerUp(surface, { clientX: 500, clientY: 50 });
    const first = sent[0] as { points: AutomationPoint[] };
    expect(first.points.map((each) => each.tick)).toEqual([AT_BAR_9, AT_BAR_9 + BAR / 2]);
  });
});

/**
 * ⛔⛔ **Review of 2026-09-25, item 5 — A STROKE THAT STARTS BEFORE THE SONG.**
 * A clip at bar 1 whose window was trimmed shows, on the roll's axis, material
 * that lies BEFORE tick 0 on the timeline. Every point drawn there clamped to
 * tick 0: several values at one tick, and a line whose start was moved without
 * its value.
 */
describe('⛔ a stroke drawn before the song starts', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  it('⛔ leaves one point per tick — never a pile at tick 0', () => {
    // The clip is at bar 1 and plays its pattern from beat 2.
    open({ clipStartTick: 0, windowStartTick: PPQ });
    useEditor.setState({ scrollTicks: 0, pixelsPerTick: LAYOUT.pixelsPerTick });
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    const at = (tick: number, value: number) => ({
      clientX: tickToX(tick, LAYOUT),
      clientY: valueToY(value, LAYOUT),
    });
    fireEvent.pointerDown(surface, { button: 0, ...at(0, 0.2) });
    fireEvent.pointerMove(surface, at(PPQ / 2, 0.4));
    fireEvent.pointerMove(surface, at(PPQ, 0.6));
    fireEvent.pointerMove(surface, at(PPQ * 1.5, 0.8));
    fireEvent.pointerUp(surface, at(PPQ * 1.5, 0.8));
    const first = sent[0] as { points: AutomationPoint[] };
    const ticks = first.points.map((each) => each.tick);
    expect(new Set(ticks).size, `⛔ several points at one tick: ${ticks.join(', ')}`).toBe(
      ticks.length,
    );
    expect(ticks).toEqual([0, PPQ / 2]);
    // ⚠ Tick 0 holds what was drawn at the window's start, not what was drawn
    // a beat before it.
    expect(first.points[0]?.value).toBeCloseTo(0.6, 1);
  });

  it('⛔ a line that starts before the song is cut at tick 0 with the value it has there', () => {
    open({ clipStartTick: 0, windowStartTick: PPQ });
    useEditor.setState({ scrollTicks: 0, pixelsPerTick: LAYOUT.pixelsPerTick });
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.click(screen.getByTestId('auto-tool-line'));
    // From 0 at source tick 0 (a beat before the song) to 1 at source 2 beats.
    fireEvent.pointerDown(surface, {
      button: 0,
      clientX: tickToX(0, LAYOUT),
      clientY: valueToY(0, LAYOUT),
    });
    fireEvent.pointerUp(surface, {
      clientX: tickToX(PPQ * 2, LAYOUT),
      clientY: valueToY(1, LAYOUT),
    });
    const first = sent[0] as { points: AutomationPoint[] };
    expect(first.points.map((each) => each.tick)).toEqual([0, PPQ]);
    expect(
      first.points[0]?.value,
      '⛔ the line kept its value from before the song at tick 0',
    ).toBeCloseTo(0.5, 2);
    expect(first.points[1]?.value).toBeCloseTo(1, 2);
  });

  it('⚠ a lane point already at tick 0 goes back where it was', () => {
    open({
      clipStartTick: 0,
      windowStartTick: PPQ,
      automation: [{ target: { on: 'volume' }, points: [point(0, 0.3)], stamps: [] }],
    });
    useEditor.setState({ scrollTicks: 0, pixelsPerTick: LAYOUT.pixelsPerTick });
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.click(screen.getByTestId('auto-tool-line'));
    fireEvent.pointerDown(surface, {
      button: 0,
      clientX: tickToX(PPQ * 2, LAYOUT),
      clientY: valueToY(0.5, LAYOUT),
    });
    fireEvent.pointerUp(surface, {
      clientX: tickToX(PPQ * 3, LAYOUT),
      clientY: valueToY(0.5, LAYOUT),
    });
    const first = sent[0] as { points: AutomationPoint[] };
    expect(first.points[0]).toEqual(point(0, 0.3));
  });
});

/** Records what the lane paints, for the tests that ask WHERE. */
function recordCanvas(): {
  rects: number[][];
  fills: unknown[];
  lit: unknown[];
  restore: () => void;
} {
  const rects: number[][] = [];
  const fills: unknown[] = [];
  const lit: unknown[] = [];
  const context = {
    setTransform: () => undefined,
    clearRect: () => undefined,
    fillRect: (...args: number[]) => {
      rects.push(args);
    },
    beginPath: () => undefined,
    moveTo: () => undefined,
    lineTo: () => undefined,
    // ⚠ A stroke of a kept path is the pen's lit line; the points' own line strokes the path
    //   being built.
    stroke: (path?: unknown) => {
      if (path !== undefined) lit.push(path);
    },
    // ⚠ The pen's (TASK-679I): the lane's measured curve filled with light under a lit line.
    fill: (path?: unknown) => {
      fills.push({ path, style: context.fillStyle });
    },
    save: () => undefined,
    restore: () => undefined,
    createLinearGradient: () => ({ addColorStop: () => undefined }),
    fillStyle: '' as unknown,
    strokeStyle: '',
    lineWidth: 1,
  };
  const spy = vi
    .spyOn(HTMLCanvasElement.prototype, 'getContext')
    .mockImplementation((() => context) as unknown as HTMLCanvasElement['getContext']);
  return {
    rects,
    fills,
    lit,
    restore: () => {
      spy.mockRestore();
    },
  };
}

/** Gives an element a layout jsdom does not — for `prepareCanvas`. */
function measuredBox(element: HTMLElement, width: number, height: number): void {
  Object.defineProperty(element, 'clientWidth', { configurable: true, value: width });
  Object.defineProperty(element, 'clientHeight', { configurable: true, value: height });
}

/** Runs the lane's next animation frame, once. */
function nextFrame(frames: FrameRequestCallback[]): void {
  const pending = frames.splice(0);
  act(() => {
    for (const run of pending) run(0);
  });
}

describe('⛔ where the lane DRAWS a point — review of 2026-09-25', () => {
  let frames: FrameRequestCallback[] = [];
  let paced: { mockRestore: () => void } | undefined;
  beforeEach(() => {
    sent.length = 0;
    frames = [];
    resetEditorForTest();
    paced = vi.spyOn(window, 'requestAnimationFrame').mockImplementation((run) => {
      frames.push(run);
      return frames.length;
    });
  });
  afterEach(() => {
    paced?.mockRestore();
  });

  it('⛔ a point on a clip at bar 9 is drawn under the roll tick it plays at', () => {
    const BAR = PPQ * 4;
    const canvas = recordCanvas();
    open({
      clipStartTick: BAR * 8,
      windowStartTick: PPQ,
      automation: [{ target: { on: 'volume' }, points: [point(BAR * 8 + PPQ, 0.5)], stamps: [] }],
    });
    useEditor.setState({ scrollTicks: 0, pixelsPerTick: LAYOUT.pixelsPerTick });
    render(<AutomationPanel />);
    measuredBox(screen.getByTestId('auto-surface'), LAYOUT.width, LAYOUT.height);
    nextFrame(frames);
    canvas.restore();
    // ⚠ A handle is a 6-pixel square centred on the point. Timeline bar 9 +
    // one beat is source tick 2 beats (the window starts a beat in).
    const handles = canvas.rects.filter((each) => each[2] === 6);
    expect(handles.map((each) => (each[0] ?? 0) + 3)).toEqual([tickToX(PPQ * 2, LAYOUT)]);
  });

  it('⛔ TASK-679I: what the lane does is in the fleet pen: filled with light under a lit line', () => {
    const canvas = recordCanvas();
    open({
      automation: [{ target: { on: 'volume' }, points: [point(0, 0.2)], stamps: [] }],
      resolved: [[0.2, 0.5, 0.9, 0.4]],
    });
    useEditor.setState({ scrollTicks: 0, pixelsPerTick: LAYOUT.pixelsPerTick });
    render(<AutomationPanel />);
    measuredBox(screen.getByTestId('auto-surface'), LAYOUT.width, LAYOUT.height);
    nextFrame(frames);
    canvas.restore();
    // ⚠ One shape filled, with the pen's gradient (never a flat colour), and one lit line.
    expect(canvas.fills).toHaveLength(1);
    const [filled] = canvas.fills as { path: unknown; style: unknown }[];
    expect(filled?.path).toBeInstanceOf(Path2D);
    expect(typeof filled?.style).toBe('object');
    expect(canvas.lit.length).toBeGreaterThan(0);
    expect(canvas.lit.every((path) => path instanceof Path2D)).toBe(true);
  });
});

/** Lays the first row of the drum grid out: `count` cells from `left`, `pitch` apart. */
function layOutSteps(left: number, pitch: number): number {
  const steps = document.querySelector('.wavelyne-drums-steps');
  if (steps === null) throw new Error('no drum grid steps rendered');
  const cells = [...steps.querySelectorAll<HTMLElement>('.wavelyne-drums-cell')];
  cells.forEach((cell, index) => {
    const at = left + index * pitch;
    cell.getBoundingClientRect = () =>
      ({
        left: at,
        top: 0,
        width: pitch - 2,
        height: 20,
        right: at + pitch - 2,
        bottom: 20,
        x: at,
        y: 0,
      }) as DOMRect;
  });
  return cells.length;
}

/**
 * ⛔⛔ **Review of 2026-09-25, item 2 — THE LANE UNDER THE DRUM GRID LINES UP
 * WITH ITS STEPS.** The `fit` lane spread the pattern over the WHOLE lane, but
 * the grid's steps begin after a 148-pixel voice column, scroll on their own,
 * and span whole steps — so a point drawn under step 1 landed about 15 % into
 * the pattern.
 */
describe('⛔ the lane under the drum grid', () => {
  const BAR = PPQ * 4;
  const STEP = PPQ / 4;

  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  function openGrid(over: Partial<EditorView> = {}): HTMLElement {
    open({ drumKit: true, clipStartTick: BAR * 8, ...over });
    render(
      <div className="wavelyne-editor">
        <DrumGrid />
        <AutomationPanel axis="fit" />
      </div>,
    );
    fireEvent.click(screen.getByTestId('auto-tool-line'));
    return sized(screen.getByTestId('auto-surface'));
  }

  it('⛔ a line drawn from step 1 to step 9 lands on those steps', () => {
    const surface = openGrid();
    // ⚠ The voice column is 148 px and a gap: step 1 begins at 152.
    expect(layOutSteps(152, 50)).toBe(16);
    fireEvent.pointerDown(surface, { button: 0, clientX: 152, clientY: 50 });
    fireEvent.pointerUp(surface, { clientX: 152 + 8 * 50, clientY: 50 });
    const first = sent[0] as { points: AutomationPoint[] };
    expect(
      first.points.map((each) => each.tick),
      '⛔ the lane did not put step 1 under step 1',
    ).toEqual([BAR * 8, BAR * 8 + 8 * STEP]);
  });

  it('⛔ follows the steps when they are scrolled', () => {
    const surface = openGrid();
    // Scrolled four steps to the left: step 5 now sits where step 1 did.
    layOutSteps(152 - 4 * 50, 50);
    fireEvent.pointerDown(surface, { button: 0, clientX: 152, clientY: 50 });
    fireEvent.pointerUp(surface, { clientX: 152 + 50, clientY: 50 });
    const first = sent[0] as { points: AutomationPoint[] };
    expect(first.points.map((each) => each.tick)).toEqual([BAR * 8 + 4 * STEP, BAR * 8 + 5 * STEP]);
  });

  it('⛔ spans whole steps, not the pattern length', () => {
    // ⚠ A pattern a hundred ticks short of a bar still draws sixteen steps, so
    // the lane's span is sixteen steps too.
    const surface = openGrid({ lengthTicks: BAR - 100, windowLengthTicks: BAR - 100 });
    expect(layOutSteps(152, 50)).toBe(16);
    fireEvent.pointerDown(surface, { button: 0, clientX: 152 + 12 * 50, clientY: 50 });
    fireEvent.pointerUp(surface, { clientX: 152 + 14 * 50, clientY: 50 });
    const first = sent[0] as { points: AutomationPoint[] };
    expect(first.points.map((each) => each.tick)).toEqual([
      BAR * 8 + 12 * STEP,
      BAR * 8 + 14 * STEP,
    ]);
  });
});

describe('⛔ TASK-1343 (1): the lane from the keyboard, its point said', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  function withTwoPoints(): void {
    open({
      automation: [
        {
          target: { on: 'volume' },
          points: [point(960, 0.5), point(1_920, 1)],
          stamps: [],
        },
      ],
    });
    useEditor.setState({ scrollTicks: 0, pixelsPerTick: LAYOUT.pixelsPerTick });
  }

  it('is reached by Tab and says no point until a key moves to one', () => {
    withTwoPoints();
    render(<AutomationPanel />);
    expect(screen.getByTestId('auto-surface').getAttribute('tabindex')).toBe('0');
    expect(screen.getByTestId('auto-point-said').textContent).toBe('No point');
  });

  it('the arrows walk the points, Home and End jump, and each is said', () => {
    withTwoPoints();
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.keyDown(surface, { key: 'ArrowRight' });
    expect(screen.getByTestId('auto-point-said').textContent).toBe(
      'Point 1 of 2, bar 1 beat 2, 50 %',
    );
    fireEvent.keyDown(surface, { key: 'ArrowRight' });
    expect(screen.getByTestId('auto-point-said').textContent).toBe(
      'Point 2 of 2, bar 1 beat 3, 100 %',
    );
    fireEvent.keyDown(surface, { key: 'Home' });
    expect(screen.getByTestId('auto-point-said').textContent).toContain('Point 1 of 2');
    fireEvent.keyDown(surface, { key: 'End' });
    expect(screen.getByTestId('auto-point-said').textContent).toContain('Point 2 of 2');
    // ⚠ Moving the cursor edits nothing.
    expect(sent).toEqual([]);
  });

  it('Up and Down move the point by 1 % (Shift: 10 %), one edit each, held within 0 … 100 %', () => {
    withTwoPoints();
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.keyDown(surface, { key: 'ArrowRight' });
    fireEvent.keyDown(surface, { key: 'ArrowUp' });
    expect((sent.at(-1) as { points: AutomationPoint[] }).points[0]?.value).toBeCloseTo(0.51, 6);
    fireEvent.keyDown(surface, { key: 'ArrowDown', shiftKey: true });
    expect((sent.at(-1) as { points: AutomationPoint[] }).points[0]?.value).toBeCloseTo(0.4, 6);
    fireEvent.keyDown(surface, { key: 'End' });
    fireEvent.keyDown(surface, { key: 'ArrowUp' });
    expect((sent.at(-1) as { points: AutomationPoint[] }).points[1]?.value).toBe(1);
  });

  it('Delete takes the point under the cursor away, as one edit, and the others stay', () => {
    withTwoPoints();
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    fireEvent.keyDown(surface, { key: 'ArrowRight' });
    fireEvent.keyDown(surface, { key: 'Delete' });
    expect(sent).toHaveLength(1);
    expect((sent[0] as { points: AutomationPoint[] }).points).toEqual([point(1_920, 1)]);
  });

  it('leaves Ctrl, Alt and the keys it does not use to the rest of the app', () => {
    withTwoPoints();
    render(<AutomationPanel />);
    const surface = sized(screen.getByTestId('auto-surface'));
    const undo = new KeyboardEvent('keydown', {
      key: 'z',
      ctrlKey: true,
      bubbles: true,
      cancelable: true,
    });
    surface.dispatchEvent(undo);
    expect(undo.defaultPrevented).toBe(false);
    const ctrlArrow = new KeyboardEvent('keydown', {
      key: 'ArrowRight',
      ctrlKey: true,
      bubbles: true,
      cancelable: true,
    });
    surface.dispatchEvent(ctrlArrow);
    expect(ctrlArrow.defaultPrevented).toBe(false);
    expect(screen.getByTestId('auto-point-said').textContent).toBe('No point');
  });
});
