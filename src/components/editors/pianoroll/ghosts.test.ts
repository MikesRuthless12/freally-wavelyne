/**
 * ⛔⛔ **GHOST NOTES, ON THE CANVAS** — B5-1.
 *
 * ⚠ **The Rust gate next door decides WHICH notes are ghosts**
 * (`ghosts_are_context_not_material.rs`). This one decides what they LOOK like,
 * and there are exactly two things a producer can be hurt by:
 *
 * 1. ⛔ **A ghost drawn on top of the notes being edited.** The paint order is
 *    the whole feature; getting it backwards makes the roll unusable in the
 *    one mode the feature exists for.
 * 2. ⛔ **A ghost that cannot be told from a quiet note.** `paintNotes` already
 *    puts velocity into the alpha, so a paler *fill* is what a real note at
 *    velocity 20 is. Ghosts are stroked outlines for exactly that reason.
 *
 * ⚠ **Painted into a recording stub**, not a real canvas: jsdom has no 2D
 * context, and what is being asserted is the sequence of calls rather than the
 * pixels.
 */

import { describe, expect, it } from 'vitest';

import type { EditorGhost } from '../../../bindings/EditorGhost';
import { fixtureNote } from '../../../test/editor';
import type { Scale } from '../../../bindings/Scale';

import { paintRoll, type RollFrame, type RollPalette } from './draw';
import { rowsOf } from './layout';

const C_MAJOR: Scale = { root: 0, kind: 'major' };

/** One call the roll made, with whatever the state was when it made it. */
interface Call {
  readonly op: string;
  readonly args: readonly unknown[];
  readonly fillStyle: string;
  readonly strokeStyle: string;
  readonly alpha: number;
}

/**
 * A 2D context that records rather than draws.
 *
 * ⚠ It captures `fillStyle`, `strokeStyle` and `globalAlpha` **at the moment of
 * each call**, because those are properties the painter sets and then reads
 * back implicitly — asserting on their final values would say nothing about
 * what any one rectangle looked like.
 */
function recorder(): { ctx: CanvasRenderingContext2D; calls: Call[] } {
  const calls: Call[] = [];
  const state = { fillStyle: '', strokeStyle: '', globalAlpha: 1, lineWidth: 1, font: '' };
  const record =
    (op: string) =>
    (...args: unknown[]): void => {
      calls.push({
        op,
        args,
        fillStyle: String(state.fillStyle),
        strokeStyle: String(state.strokeStyle),
        alpha: state.globalAlpha,
      });
    };
  const stack: (typeof state)[] = [];
  const ctx = {
    get fillStyle() {
      return state.fillStyle;
    },
    set fillStyle(value: string) {
      state.fillStyle = value;
    },
    get strokeStyle() {
      return state.strokeStyle;
    },
    set strokeStyle(value: string) {
      state.strokeStyle = value;
    },
    get globalAlpha() {
      return state.globalAlpha;
    },
    set globalAlpha(value: number) {
      state.globalAlpha = value;
    },
    lineWidth: 1,
    font: '',
    textBaseline: 'middle',
    save: () => {
      stack.push({ ...state });
    },
    restore: () => {
      Object.assign(state, stack.pop() ?? state);
    },
    clearRect: record('clearRect'),
    fillRect: record('fillRect'),
    strokeRect: record('strokeRect'),
    fillText: record('fillText'),
    setLineDash: () => undefined,
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, calls };
}

/** ⚠ Distinct strings per token, so a call can be traced back to its colour. */
const PALETTE = {
  surface: 'surface',
  surface2: 'surface2',
  border: 'border',
  text: 'text',
  textMuted: 'textMuted',
  primary: 'primary',
  signal: 'signal',
  gridBar: 'gridBar',
  gridBeat: 'gridBeat',
} as unknown as RollPalette;

function frame(over: Partial<RollFrame> = {}): RollFrame {
  return {
    layout: {
      rows: rowsOf(C_MAJOR, false),
      rowHeight: 10,
      // ⛔ **Scrolled to where the notes are.** The roll runs high at the top,
      // so pitch 60 sits 670 px down an unscrolled surface and every assertion
      // here would pass on a painter that draws nothing at all. ⚠ This is the
      // `openingScrollY` the store computes for a real clip, spelled out.
      scrollY: 600,
      scrollTicks: 0,
      pixelsPerTick: 0.1,
    },
    palette: PALETTE,
    width: 800,
    height: 400,
    notes: [],
    ghosts: [],
    selection: new Set(),
    scale: C_MAJOR,
    lengthTicks: 3840,
    ppq: 960,
    gridTicks: 240,
    marquee: null,
    windowStartTick: 0,
    windowLengthTicks: 3840,
    // ⛔ TASK-437F: a 4/4 song, the source at its start; distinct strings per colour.
    signatures: [{ tick: 0, numerator: 4, denominator: 4 }],
    offset: 0,
    grid: { ground: 'ground', bar: 'gridBar', beat: 'gridBeat', step: 'gridStep', shade: 'shade' },
    ...over,
  };
}

// ⚠ The shared fixture — see `src/test/editor.ts`.
const NOTE = fixtureNote();

const GHOST: EditorGhost = {
  startTick: 0,
  lengthTicks: 480,
  pitch: 64,
  velocity: 100,
};

describe('ghost notes', () => {
  it('⛔ draws NOTHING when none were asked for', () => {
    // The negative control. Without it every assertion below passes on a
    // painter that outlines every note in the roll.
    const { ctx, calls } = recorder();
    paintRoll(ctx, frame({ notes: [NOTE] }));
    expect(calls.filter((call) => call.strokeStyle === 'textMuted')).toHaveLength(0);
  });

  it('⛔⛔ paints them BEHIND the notes, never over them', () => {
    // ▶ The paint order IS the feature. A ghost on top of the phrase a producer
    // is writing makes the roll unusable in the one mode it exists for.
    const { ctx, calls } = recorder();
    paintRoll(ctx, frame({ notes: [NOTE], ghosts: [GHOST] }));

    const ghostAt = calls.findIndex(
      (call) => call.op === 'strokeRect' && call.strokeStyle === 'textMuted',
    );
    const noteAt = calls.findIndex(
      (call) => call.op === 'fillRect' && call.fillStyle === 'primary',
    );
    expect(ghostAt).toBeGreaterThanOrEqual(0);
    expect(noteAt).toBeGreaterThanOrEqual(0);
    expect(ghostAt).toBeLessThan(noteAt);
  });

  it('⛔ outlines them rather than filling them, so a ghost is not a quiet note', () => {
    // ▶ `paintNotes` puts velocity into the alpha, so a paler FILL is exactly
    // what a real note at velocity 20 already is. A producer deciding which
    // notes are theirs must not have to compare two shades of the same shape.
    const { ctx, calls } = recorder();
    paintRoll(ctx, frame({ ghosts: [GHOST] }));

    expect(calls.some((call) => call.op === 'strokeRect' && call.strokeStyle === 'textMuted')).toBe(
      true,
    );
    // ⛔ And it never borrows either of the colours that already mean something:
    // `primary` is an editable note and `signal` is a selected one.
    //
    // ⚠ **Narrowed to NOTE-SIZED rectangles on purpose.** `paintWindow` draws
    // the clip's two window marks in `signal`, full height — legitimately — and
    // an assertion that just looked for the colour would have caught those and
    // read as a ghost bug. A filled rectangle one row tall in a note's colour is
    // the thing that would actually be wrong.
    const noteSized = calls.filter(
      (call) =>
        call.op === 'fillRect' &&
        (call.fillStyle === 'primary' || call.fillStyle === 'signal') &&
        Number(call.args[3]) <= 10,
    );
    expect(noteSized).toHaveLength(0);
  });

  it('⛔ never reaches full opacity, however hard the ghost was struck', () => {
    // ⚠ A ghost as solid as a note is a note. `paintNotes` reaches 1.0 at
    // velocity 127; this must not.
    const { ctx, calls } = recorder();
    paintRoll(ctx, frame({ ghosts: [{ ...GHOST, velocity: 127 }] }));
    const stroke = calls.find(
      (call) => call.op === 'strokeRect' && call.strokeStyle === 'textMuted',
    );
    expect(stroke?.alpha).toBeLessThan(1);
  });

  it('⛔ draws a ghost that started BEFORE this clip, at its true position', () => {
    // ⚠ The signed `startTick` is what makes this possible. A painter that
    // clamped to zero would pile a bar of somebody else's part onto the first
    // beat — a drawing that says something false.
    const { ctx, calls } = recorder();
    paintRoll(ctx, frame({ ghosts: [{ ...GHOST, startTick: -960, lengthTicks: 1920 }] }));
    const stroke = calls.find(
      (call) => call.op === 'strokeRect' && call.strokeStyle === 'textMuted',
    );
    expect(stroke).toBeDefined();
    // ⚠ Its WIDTH is the full 1 920 ticks, not the part after tick zero.
    expect(Number(stroke?.args[2])).toBeCloseTo(1920 * 0.1 - 1, 5);
    // ⛔⛔ **AND ITS X IS NEGATIVE — IT IS CLIPPED BY THE GUTTER, NOT MOVED.**
    //
    // ▶ The first draft clamped x to the gutter while keeping the full width,
    // which TRANSLATES the rectangle: a ghost starting a bar off-screen appeared
    // flush against the gutter and ending a whole bar later than it does, with
    // its stroked left edge reading as *"this note starts here"*. ⚠ The width
    // assertion above passed over that bug, which is why the position is now
    // asserted too.
    const gutterX = 44;
    expect(Number(stroke?.args[0])).toBeCloseTo(gutterX + -960 * 0.1 + 0.5, 5);
  });

  it('⛔ leaves out a ghost whose pitch the FOLDED roll is not drawing', () => {
    // ▶ The same rule `noteBox` follows for real notes: a pitch out of key has
    // no row in a folded roll, and forcing one onto row zero would put
    // somebody else's accidental on the top line.
    const rows = rowsOf(C_MAJOR, true);
    const folded = {
      rows,
      rowHeight: 10,
      // ⚠ Centred on pitch 64's own row, which a fold puts somewhere quite
      // different from where an unfolded roll does.
      scrollY: Math.max(0, rows.indexOf(64) * 10 - 100),
      scrollTicks: 0,
      pixelsPerTick: 0.1,
    };
    const { ctx, calls } = recorder();
    // ⚠ C sharp — not in C major, so the folded roll has no row for it.
    paintRoll(ctx, frame({ layout: folded, ghosts: [{ ...GHOST, pitch: 61 }] }));
    expect(
      calls.filter((call) => call.op === 'strokeRect' && call.strokeStyle === 'textMuted'),
    ).toHaveLength(0);

    // ⚠ The positive half, or the assertion above passes on a painter that
    // draws no ghosts at all in a folded roll.
    const second = recorder();
    paintRoll(second.ctx, frame({ layout: folded, ghosts: [{ ...GHOST, pitch: 64 }] }));
    expect(
      second.calls.filter((call) => call.op === 'strokeRect' && call.strokeStyle === 'textMuted')
        .length,
    ).toBeGreaterThan(0);
  });
});
