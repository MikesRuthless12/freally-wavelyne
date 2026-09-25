/**
 * ⛔ **The pointer gesture for every editor** — TASK-054.
 *
 * Every editor surface does the same five things with a pointer: sweep a
 * marquee over empty ground, move what is selected, copy it instead, and drag
 * either edge to change a length. FR-021 names them once and the roadmap is
 * explicit that **a second implementation of any of them is a defect**.
 *
 * ⚠ **Only the piano roll drives this today.** The arrangement's `Timeline`
 * still runs a gesture union of its own, and the drum grid and the automation
 * lane read a press their own way — see the note in `index.ts`.
 *
 * ⛔ **It knows nothing about ticks, pitches, tracks or pixels.** A surface
 * hit-tests its own content and hands in a [`Grab`]; this decides what the
 * gesture IS and what it has become, and hands back a [`Motion`] the surface
 * turns into its own units. That division is the whole reason one module can
 * serve a note grid and a two-hour timeline.
 *
 * ⚠ **A pure state machine, deliberately.** No React, no canvas, no DOM. It is
 * driven by three calls — `down`, `move`, `up` — so a test can drive a whole
 * drag in three lines and a surface can drive it from pointer events, from a
 * touch, or from a script.
 *
 * ⚠ **The threshold is shared with `lib/pointerDrag`.** A gesture that starts
 * after four pixels in one place and two in another is two different products.
 */

import { THRESHOLD_PX } from '../../../lib/pointerDrag';

export { THRESHOLD_PX };

/** Where a pointer is, in the surface's own pixels. */
export interface Point {
  readonly x: number;
  readonly y: number;
}

/**
 * What the pointer went down on, as the surface understands it.
 *
 * ⚠ `null` means empty ground, which is what makes a marquee rather than a
 * move — the one decision this module cannot make for itself.
 */
export interface Grab {
  /** Which item, in the surface's own identifiers. */
  readonly id: string;
  /**
   * Which part of it. ⛔ `start`/`end` are the EDGES, and they resize rather
   * than move — FR-021's *edge-drag length*.
   */
  readonly part: 'body' | 'start' | 'end';
}

/** What the producer asked for, decided from the grab and the modifiers. */
export type GestureKind = 'none' | 'marquee' | 'move' | 'copy' | 'resize-start' | 'resize-end';

/** The modifiers, named so a caller cannot pass them in the wrong order. */
export interface Modifiers {
  /** `Ctrl` on Windows and Linux, `⌘` on macOS. */
  readonly mod: boolean;
  readonly shift: boolean;
  readonly alt: boolean;
  /** ⚠ The MIDDLE button, which FR-021 gives its own meaning: move. */
  readonly middle: boolean;
}

/** Nothing held down. ⚠ Spread over it rather than writing four falses. */
export const NO_MODIFIERS: Modifiers = { mod: false, shift: false, alt: false, middle: false };

/** What a gesture has become, for the surface to apply. */
export interface Motion {
  readonly kind: GestureKind;
  /** What was grabbed, or `null` for a marquee. */
  readonly grab: Grab | null;
  /** Where it started. */
  readonly from: Point;
  /** Where the pointer is now. */
  readonly to: Point;
  /**
   * ⛔ Has it moved far enough to BE a drag?
   *
   * A press and release that never passed the threshold is a click, and the
   * surfaces use that to mean their own things — the arrangement locates the
   * playhead with it. Reporting a zero-distance drag instead would make every
   * click a one-tick move and fill the undo log with gestures nobody made.
   */
  readonly dragging: boolean;
}

/** The gesture in flight, or `null` between gestures. */
type State = {
  readonly kind: GestureKind;
  readonly grab: Grab | null;
  readonly from: Point;
  to: Point;
  dragging: boolean;
} | null;

/**
 * ⛔ **What a press means**, before anything has moved.
 *
 * The rules, and each is somebody's muscle memory:
 *
 * - **Empty ground → a marquee.** Always, whatever is held.
 * - **An edge → resize**, whatever is held. FR-021's *edge-drag length*: a
 *   producer reaching for an edge has already said what they mean, and letting
 *   a modifier turn it into a copy would make the edge unreliable.
 * - **`Mod`-drag on a body → copy.** FR-021 names `Ctrl/Cmd`-drag.
 * - **`Alt`-drag on a body → copy too**, because that is what shipped in the
 *   arrangement at TASK-048 and is in a producer's fingers already. ⚠ Both,
 *   deliberately: taking one away to satisfy a spec would be a regression a
 *   producer feels and the spec would not notice.
 * - **The middle button on a body → move**, FR-021's *middle-drag move* — the
 *   one that works no matter which modifier is being held for something else.
 */
export function kindOf(grab: Grab | null, keys: Modifiers): GestureKind {
  if (grab === null) return 'marquee';
  if (grab.part === 'start') return 'resize-start';
  if (grab.part === 'end') return 'resize-end';
  if (keys.middle) return 'move';
  return keys.mod || keys.alt ? 'copy' : 'move';
}

/**
 * ⛔ **The gesture, from press to release.**
 *
 * One instance per surface, held across events — the piano roll keeps it in a
 * `useRef`, and a test just makes one.
 */
export class PointerGesture {
  private state: State = null;

  /** Whether a gesture is in flight at all. */
  get active(): boolean {
    return this.state !== null;
  }

  /** What it currently is, or `'none'`. */
  get kind(): GestureKind {
    return this.state?.kind ?? 'none';
  }

  /** Begins a gesture. ⚠ Returns what it is, so a caller can branch at once. */
  down(at: Point, grab: Grab | null, keys: Modifiers = NO_MODIFIERS): GestureKind {
    const kind = kindOf(grab, keys);
    this.state = { kind, grab, from: at, to: at, dragging: false };
    return kind;
  }

  /**
   * Moves it. ⚠ `null` when no gesture is in flight, so a surface can ignore
   * a stray move without asking first.
   */
  move(at: Point): Motion | null {
    const state = this.state;
    if (state === null) return null;
    state.to = at;
    // ⚠ Latched: once it is a drag it stays one, even if the pointer comes
    // back inside the threshold. Otherwise a producer who overshoots and
    // corrects turns their own drag back into a click.
    if (!state.dragging && distance(state.from, at) >= THRESHOLD_PX) {
      state.dragging = true;
    }
    return snapshot(state);
  }

  /** Ends it, and answers what it was. ⚠ `null` if nothing was in flight. */
  up(at?: Point): Motion | null {
    const state = this.state;
    if (state === null) return null;
    if (at !== undefined) {
      state.to = at;
      if (!state.dragging && distance(state.from, at) >= THRESHOLD_PX) {
        state.dragging = true;
      }
    }
    this.state = null;
    return snapshot(state);
  }

  /**
   * ⛔ **Abandons it, changing nothing** — `Esc`, or a `pointercancel`.
   *
   * The OS takes a pointer when a touch becomes a scroll or a window loses
   * capture. A gesture left in flight then resumes on the next press, which is
   * a producer's abandoned drag landing on a clip they never touched.
   */
  cancel(): void {
    this.state = null;
  }
}

function distance(from: Point, to: Point): number {
  return Math.hypot(to.x - from.x, to.y - from.y);
}

function snapshot(state: NonNullable<State>): Motion {
  return {
    kind: state.kind,
    grab: state.grab,
    from: state.from,
    to: state.to,
    dragging: state.dragging,
  };
}

/** A rectangle in surface pixels, normalised so width and height are positive. */
export interface Rect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/**
 * The marquee's rectangle, whichever way it was dragged.
 *
 * ⚠ Normalised here rather than by each surface: a marquee dragged up and to
 * the left is the ordinary case, and every consumer would otherwise write the
 * same four `Math.min` calls.
 */
export function marqueeRect(motion: Motion): Rect {
  const x = Math.min(motion.from.x, motion.to.x);
  const y = Math.min(motion.from.y, motion.to.y);
  return {
    x,
    y,
    width: Math.abs(motion.to.x - motion.from.x),
    height: Math.abs(motion.to.y - motion.from.y),
  };
}

/**
 * Whether two rectangles touch at all. ⚠ Touching counts — a marquee that only
 * caught what it fully contained would miss every long clip.
 */
export function overlaps(a: Rect, b: Rect): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}
