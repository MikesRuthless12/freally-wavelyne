/**
 * A chord diagram (PRD FR-061), over a guitar's staff where a chord comes in: the shape the
 * fretting hand makes, as chord books draw it — the strings upright, the lowest at the left; the
 * frets across, the nut thick at the top, or the first fret's number beside a shape up the neck;
 * a dot where a finger stops a string, × over a string not played, o over an open one, and an arc
 * over a barre. VexFlow draws none: this is our own, on its context.
 */

import type { RenderContext } from 'vexflow/bravura';

/** A chord's shape, from the plan's frets struck together. */
export interface ChordShape {
  /** Each string's fret, the lowest string first: `null` not played (×), 0 open (o). */
  frets: (number | null)[];
  /** One finger laid across strings `from` to `to` (the plan's strings) at `fret`. */
  barre?: { fret: number; from: number; to: number };
}

/** The room over a staff for its diagrams (notation units). */
export const DIAGRAM_ROOM = 46;
/** How far below the room's top a diagram starts. */
const DIAGRAM_TOP = 4;
const STRING_GAP = 5;
const FRET_GAP = 6;
/** The frets a diagram shows, unless the shape spans more. */
const ROWS = 4;
/** The row over the nut where × and o stand. */
const MARKS = 6;
const NUMBER_SIZE = 7;

/** A diagram's width: its strings, `STRING_GAP` apart. */
export const diagramWidth = (strings: number) => (strings - 1) * STRING_GAP;

/** The frets a shape stops, its barre's among them. */
const stopped = (shape: ChordShape) =>
  [...shape.frets, shape.barre?.fret].filter((f): f is number => f != null && f > 0);

/** The fret a diagram starts at: the nut's, unless the shape sits above the first `ROWS` frets. */
export function baseFret(shape: ChordShape): number {
  const frets = stopped(shape);
  return frets.length && Math.max(...frets) > ROWS ? Math.min(...frets) : 1;
}

/**
 * Draw `shape` with its left string at `left`, in the diagram room whose top is `room`.
 * Returns its right edge (its base fret's number included).
 */
export function drawChordDiagram(
  ctx: RenderContext,
  shape: ChordShape,
  left: number,
  room: number,
): number {
  const width = diagramWidth(shape.frets.length);
  const base = baseFret(shape);
  const rows = Math.max(ROWS, ...stopped(shape).map((f) => f - base + 1));
  const top = room + DIAGRAM_TOP;
  const grid = top + MARKS;
  const xOf = (s: number) => left + s * STRING_GAP;
  const yOf = (fret: number) => grid + (fret - base + 0.5) * FRET_GAP;
  ctx.openGroup('chord-diagram');
  ctx.save();
  ctx.setLineWidth(0.6);
  ctx.beginPath();
  shape.frets.forEach((_, s) => {
    ctx.moveTo(xOf(s), grid);
    ctx.lineTo(xOf(s), grid + rows * FRET_GAP);
  });
  for (let r = 0; r <= rows; r++) {
    ctx.moveTo(left, grid + r * FRET_GAP);
    ctx.lineTo(left + width, grid + r * FRET_GAP);
  }
  ctx.stroke();
  let right = left + width;
  if (base === 1) {
    ctx.fillRect(left - 0.3, grid - 1.6, width + 0.6, 1.6);
  } else {
    const label = String(base);
    ctx.setFont('sans-serif', NUMBER_SIZE, 'normal');
    ctx.fillText(label, right + 2, yOf(base) + 2.5);
    right += 2 + label.length * 4.5;
  }
  shape.frets.forEach((fret, s) => {
    const x = xOf(s);
    ctx.beginPath();
    if (fret === null) {
      ctx.moveTo(x - 1.5, top + 1);
      ctx.lineTo(x + 1.5, top + 4);
      ctx.moveTo(x + 1.5, top + 1);
      ctx.lineTo(x - 1.5, top + 4);
      ctx.stroke();
    } else if (fret === 0) {
      ctx.arc(x, top + 2.5, 1.5, 0, Math.PI * 2, false);
      ctx.stroke();
    } else {
      ctx.arc(x, yOf(fret), 1.9, 0, Math.PI * 2, false);
      ctx.fill();
    }
  });
  if (shape.barre) {
    // Through the barre's end dots, bowed clear of the nut.
    const { fret, from, to } = shape.barre;
    const y = yOf(fret);
    ctx.setLineWidth(1.4);
    ctx.beginPath();
    ctx.moveTo(xOf(from), y);
    ctx.quadraticCurveTo((xOf(from) + xOf(to)) / 2, y - 3, xOf(to), y);
    ctx.stroke();
  }
  ctx.restore();
  ctx.closeGroup();
  return right;
}
