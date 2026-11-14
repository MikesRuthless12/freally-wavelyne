/**
 * ⛔⛔ **THE WAVETABLE, DRAWN OUR WAY** — TASK-674: the geometry of the two views, as pure
 * functions (tested without a page).
 *
 * - **The stack** (3-D): every drawn frame a ridge, the first at the front and low on the
 *   right, each later one stepped back up to the LEFT along a depth rail, in a parallel oblique
 *   projection painted back to front — each ridge filled down to its own floor in the display's
 *   own ground, so a ridge in front hides what is behind it. No perspective and no CSS 3-D (the
 *   WebKit rule): the depth is drawn, never composited.
 * - **The frame** (2-D): the table read where the oscillator is, between its two nearest frames
 *   as the engine reads them (a linear blend of the two), with its zero line.
 *
 * ⛔ Every line is the table's own samples (`wavetable_table`); nothing is drawn without them.
 */

import type { TableView } from '../../../bindings/TableView';

/** The stack's own units. */
export const STACK_WIDTH = 360;
export const STACK_HEIGHT = 200;
/** How far back the stack reaches, across and up, in its units. */
const DEPTH_X = 96;
const DEPTH_Y = 104;
/** The space around it. */
const PAD = 8;
/** A ridge's height above (and below) its floor line. */
const AMPLITUDE = 30;

/** The 2-D view's own units. */
export const FRAME_WIDTH = 360;
export const FRAME_HEIGHT = 120;

/** One ridge of the stack. */
export interface Ridge {
  /** The table's frame it draws. */
  readonly frame: number;
  /** Its line. */
  readonly line: string;
  /** Its line closed down to its floor — what hides the ridges behind it. */
  readonly body: string;
  /** Where its floor is, as the rail draws it: `[x, y]`. */
  readonly foot: readonly [number, number];
}

/** A frame's samples out of a view. */
export function frameSamples(view: TableView, shownAt: number): readonly number[] {
  const from = shownAt * view.points;
  return view.samples.slice(from, from + view.points);
}

/** ⛔ Where shown frame `at` of `count` stands: its floor's start and how far back it is. */
function origin(at: number, count: number): { readonly x: number; readonly y: number } {
  const depth = count <= 1 ? 0 : at / (count - 1);
  return {
    // ⚠ Back is up and to the LEFT: the front ridge sits low on the right.
    x: PAD + DEPTH_X * (1 - depth),
    y: STACK_HEIGHT - PAD - AMPLITUDE - DEPTH_Y * depth,
  };
}

/** ⛔ **The stack's ridges, back first** — the order they are painted in. */
export function ridges(view: TableView): readonly Ridge[] {
  const count = view.shown.length;
  if (count === 0 || view.points < 2) return [];
  const span = STACK_WIDTH - 2 * PAD - DEPTH_X;
  const out: Ridge[] = [];
  for (let at = count - 1; at >= 0; at -= 1) {
    const { x, y } = origin(at, count);
    const samples = frameSamples(view, at);
    const points = samples.map((value, index) => {
      const px = x + (index / (samples.length - 1)) * span;
      const py = y - Math.max(-1, Math.min(1, value)) * AMPLITUDE;
      return `${px.toFixed(1)},${py.toFixed(1)}`;
    });
    const floor = (y + AMPLITUDE).toFixed(1);
    out.push({
      frame: view.shown[at] ?? at,
      line: `M${points.join(' L')}`,
      body: `M${x.toFixed(1)},${floor} L${points.join(' L')} L${(x + span).toFixed(1)},${floor} Z`,
      foot: [x, y + AMPLITUDE],
    });
  }
  return out;
}

/** ⛔ The depth rail: from the front ridge's floor to the back one's. */
export function rail(view: TableView): readonly [number, number, number, number] | null {
  const count = view.shown.length;
  if (count === 0) return null;
  const front = origin(0, count);
  const back = origin(count - 1, count);
  return [front.x, front.y + AMPLITUDE, back.x, back.y + AMPLITUDE];
}

/** ⛔ Where a position (`0 ..= 1`) of the table falls on the rail. */
export function railAt(view: TableView, position: number): readonly [number, number] | null {
  const line = rail(view);
  if (line === null) return null;
  const share = Math.max(0, Math.min(1, position));
  return [line[0] + (line[2] - line[0]) * share, line[1] + (line[3] - line[1]) * share];
}

/**
 * ⛔ **The shown frame nearest a position** — what the stack lights. `-1` for a view with none.
 * ⚠ Positions run across the table's own frames; the shown ones may be a spread of them.
 */
export function nearestShown(view: TableView, position: number): number {
  if (view.shown.length === 0) return -1;
  const target = Math.max(0, Math.min(1, position)) * Math.max(0, view.frames - 1);
  let best = 0;
  view.shown.forEach((frame, at) => {
    if (Math.abs(frame - target) < Math.abs((view.shown[best] ?? 0) - target)) best = at;
  });
  return best;
}

/**
 * ⛔ **The frame where the oscillator reads** — the two shown frames either side of the
 * position, blended as the engine blends its own two. Empty for a view with none.
 */
export function frameAt(view: TableView, position: number): readonly number[] {
  const count = view.shown.length;
  if (count === 0) return [];
  if (count === 1) return frameSamples(view, 0);
  const target = Math.max(0, Math.min(1, position)) * Math.max(0, view.frames - 1);
  let below = 0;
  for (let at = 0; at < count; at += 1) {
    if ((view.shown[at] ?? 0) <= target) below = at;
  }
  const above = Math.min(count - 1, below + 1);
  const from = view.shown[below] ?? 0;
  const to = view.shown[above] ?? from;
  const mix = to > from ? (target - from) / (to - from) : 0;
  const a = frameSamples(view, below);
  const b = frameSamples(view, above);
  return a.map((value, index) => value + ((b[index] ?? value) - value) * mix);
}

/** ⛔ A frame's line across the 2-D view. */
export function frameLine(samples: readonly number[]): string {
  if (samples.length < 2) return '';
  const middle = FRAME_HEIGHT / 2;
  const reach = middle - 6;
  return `M${samples
    .map((value, index) => {
      const x = (index / (samples.length - 1)) * FRAME_WIDTH;
      const y = middle - Math.max(-1, Math.min(1, value)) * reach;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' L')}`;
}

/** Which frame of the table a position reads, counted from one, for the readout. */
export function frameNumber(view: TableView, position: number): number {
  return Math.round(Math.max(0, Math.min(1, position)) * Math.max(0, view.frames - 1)) + 1;
}
