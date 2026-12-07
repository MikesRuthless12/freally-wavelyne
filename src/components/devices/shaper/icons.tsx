/**
 * ⛔ **WAVELYNE SHAPER'S OWN ICONS, IN THE APP'S GLYPH FAMILY** — TASK-654.
 *
 * The editor needs a few marks the family (`glyphs/geometry.ts`, § F-34) does not have yet: a
 * power switch, earlier and later, the three pens, redo, snap, taller and flatter, fill, ease,
 * soften, triple time, tilt and tap. Drawn here on the family's own grid and rules — 24 × 24,
 * `currentColor`, stroke 2, square caps — from its own primitives, so they read as one set.
 * ⚠ Kept in this folder until the glyph unification task folds them into the family (and its
 * silhouette gate); `aria-hidden`, as every glyph is: the button around one carries its name.
 */

import { GRID, STROKE, type Primitive } from '../../glyphs/geometry';

/** Turns one primitive into the SVG element that draws it (as `Glyph.tsx` does). */
function draw(primitive: Primitive, key: number) {
  const filled = 'fill' in primitive && primitive.fill === true;
  const shared = {
    key,
    fill: filled ? 'currentColor' : 'none',
    stroke: 'currentColor',
    strokeWidth: STROKE,
    strokeLinecap: 'square',
    strokeLinejoin: 'round',
  } as const;
  switch (primitive.kind) {
    case 'line':
      return (
        <line {...shared} x1={primitive.x1} y1={primitive.y1} x2={primitive.x2} y2={primitive.y2} />
      );
    case 'polyline': {
      const points = primitive.points.map(([x, y]) => `${x},${y}`).join(' ');
      return primitive.closed === true ? (
        <polygon {...shared} points={points} />
      ) : (
        <polyline {...shared} points={points} />
      );
    }
    case 'rect':
      return (
        <rect
          {...shared}
          x={primitive.x}
          y={primitive.y}
          width={primitive.width}
          height={primitive.height}
        />
      );
    case 'circle':
      return <circle {...shared} cx={primitive.cx} cy={primitive.cy} r={primitive.r} />;
    case 'quad':
      return (
        <path
          {...shared}
          fill="none"
          d={`M ${primitive.x1} ${primitive.y1} Q ${primitive.cx} ${primitive.cy} ${primitive.x2} ${primitive.y2}`}
        />
      );
  }
}

/** ⛔ The marks, each a list of the family's primitives. */
export const SHAPER_ICONS = {
  /** A power switch: a broken ring and its stem. */
  power: [
    { kind: 'quad', x1: 7, y1: 7, cx: 2, cy: 14, x2: 8, y2: 19.5 },
    { kind: 'quad', x1: 8, y1: 19.5, cx: 12, cy: 22, x2: 16, y2: 19.5 },
    { kind: 'quad', x1: 16, y1: 19.5, cx: 22, cy: 14, x2: 17, y2: 7 },
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 12 },
  ],
  /** An arrow up: earlier in the chain. */
  earlier: [
    { kind: 'line', x1: 12, y1: 20, x2: 12, y2: 5 },
    {
      kind: 'polyline',
      points: [
        [6, 11],
        [12, 5],
        [18, 11],
      ],
    },
  ],
  /** An arrow down: later in the chain. */
  later: [
    { kind: 'line', x1: 12, y1: 4, x2: 12, y2: 19 },
    {
      kind: 'polyline',
      points: [
        [6, 13],
        [12, 19],
        [18, 13],
      ],
    },
  ],
  /** A straight stroke between two dots: the line pen. */
  linePen: [
    { kind: 'circle', cx: 4.5, cy: 19.5, r: 1.6, fill: true },
    { kind: 'line', x1: 6, y1: 18, x2: 18, y2: 6 },
    { kind: 'circle', cx: 19.5, cy: 4.5, r: 1.6, fill: true },
  ],
  /** A bow between two dots: the arc pen. */
  arcPen: [
    { kind: 'circle', cx: 4.5, cy: 19.5, r: 1.6, fill: true },
    { kind: 'quad', x1: 5.5, y1: 17.5, cx: 7, cy: 5, x2: 18, y2: 4.5 },
    { kind: 'circle', cx: 19.5, cy: 4.5, r: 1.6, fill: true },
  ],
  /** An S between two dots: the S pen. */
  sPen: [
    { kind: 'circle', cx: 4.5, cy: 19.5, r: 1.6, fill: true },
    { kind: 'quad', x1: 6, y1: 19.5, cx: 12, cy: 19.5, x2: 12, y2: 12 },
    { kind: 'quad', x1: 12, y1: 12, cx: 12, cy: 4.5, x2: 18, y2: 4.5 },
    { kind: 'circle', cx: 19.5, cy: 4.5, r: 1.6, fill: true },
  ],
  /** Undo's hook turned the other way: redo. */
  redo: [
    {
      kind: 'polyline',
      points: [
        [16, 4],
        [20, 8],
        [16, 12],
      ],
    },
    { kind: 'quad', x1: 20, y1: 8, cx: 4, cy: 6, x2: 6, y2: 20 },
  ],
  /** A dot held on a grid line: snap. */
  snap: [
    { kind: 'line', x1: 5, y1: 3, x2: 5, y2: 21 },
    { kind: 'line', x1: 12, y1: 3, x2: 12, y2: 21 },
    { kind: 'line', x1: 19, y1: 3, x2: 19, y2: 21 },
    { kind: 'circle', cx: 12, cy: 12, r: 3, fill: true },
  ],
  /** A bar pushed apart from its middle: taller. */
  taller: [
    { kind: 'line', x1: 4, y1: 12, x2: 20, y2: 12 },
    {
      kind: 'polyline',
      points: [
        [8, 7],
        [12, 3],
        [16, 7],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [8, 17],
        [12, 21],
        [16, 17],
      ],
    },
  ],
  /** Two arrows pressing on a bar: flatter. */
  flatter: [
    { kind: 'line', x1: 4, y1: 12, x2: 20, y2: 12 },
    {
      kind: 'polyline',
      points: [
        [8, 3],
        [12, 7],
        [16, 3],
      ],
    },
    {
      kind: 'polyline',
      points: [
        [8, 21],
        [12, 17],
        [16, 21],
      ],
    },
  ],
  /** A wave touching its frame top and bottom: fill the graph. */
  fill: [
    { kind: 'line', x1: 3, y1: 3, x2: 21, y2: 3 },
    { kind: 'line', x1: 3, y1: 21, x2: 21, y2: 21 },
    { kind: 'quad', x1: 3, y1: 19, cx: 7.5, cy: -2, x2: 12, y2: 12 },
    { kind: 'quad', x1: 12, y1: 12, cx: 16.5, cy: 26, x2: 21, y2: 5 },
  ],
  /** A corner eased round: ease every segment. */
  ease: [
    { kind: 'quad', x1: 3, y1: 20, cx: 12, cy: 20, x2: 12, y2: 12 },
    { kind: 'quad', x1: 12, y1: 12, cx: 12, cy: 4, x2: 21, y2: 4 },
  ],
  /** A step whose riser leans: soften the jumps. */
  soften: [
    {
      kind: 'polyline',
      points: [
        [3, 19],
        [9, 19],
        [15, 5],
        [21, 5],
      ],
    },
    { kind: 'line', x1: 12, y1: 5, x2: 12, y2: 9 },
  ],
  /** Three small bows in a row: triple time. */
  triple: [
    { kind: 'quad', x1: 3, y1: 17, cx: 5, cy: 6, x2: 8, y2: 17 },
    { kind: 'quad', x1: 9.5, y1: 17, cx: 11.5, cy: 6, x2: 14.5, y2: 17 },
    { kind: 'quad', x1: 16, y1: 17, cx: 18, cy: 6, x2: 21, y2: 17 },
  ],
  /** A bar lifted at one end: tilt up. */
  tiltUp: [
    { kind: 'line', x1: 3, y1: 18, x2: 21, y2: 8 },
    { kind: 'line', x1: 3, y1: 21, x2: 21, y2: 21 },
  ],
  /** A bar lowered at one end: tilt down. */
  tiltDown: [
    { kind: 'line', x1: 3, y1: 8, x2: 21, y2: 18 },
    { kind: 'line', x1: 3, y1: 21, x2: 21, y2: 21 },
  ],
  /** A finger's tap on a pad, its ripple over it. */
  tap: [
    { kind: 'rect', x: 5, y: 15, width: 14, height: 6 },
    { kind: 'line', x1: 12, y1: 4, x2: 12, y2: 11 },
    { kind: 'quad', x1: 6, y1: 7, cx: 12, cy: 1, x2: 18, y2: 7 },
  ],
} as const satisfies Record<string, readonly Primitive[]>;

export type ShaperIconName = keyof typeof SHAPER_ICONS;

/** ⛔ One of the marks, at the cap's size. */
export function ShaperIcon({ name, size = 18 }: { name: ShaperIconName; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${GRID} ${GRID}`}
      aria-hidden="true"
      focusable="false"
      data-icon={name}
    >
      {(SHAPER_ICONS[name] as readonly Primitive[]).map(draw)}
    </svg>
  );
}
