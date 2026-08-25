/**
 * Draws one of the twelve panel glyphs — § F-34.
 *
 * ⛔ **Inline SVG in `currentColor`**, never an image file and never a font, so
 * a glyph takes the theme automatically and inherits the lit/dim state of the
 * button it sits in. ⛔ **The colour is decided here and only here**: the
 * geometry module has no colour in it at all, which is what
 * `glyphs.tokens.test.ts` asserts.
 *
 * ⚠ `aria-hidden`, always. A glyph is never the accessible name of anything —
 * the button around it carries a real label and a tooltip. An icon that
 * announces itself twice, once as an image and once as a label, is worse than
 * one that says nothing.
 */

import { GLYPHS, GRID, STROKE, type GlyphName, type Primitive } from './geometry';

/** Turns one primitive into the SVG element that draws it. */
function draw(primitive: Primitive, key: number) {
  const filled = 'fill' in primitive && primitive.fill === true;
  const shared = {
    key,
    fill: filled ? 'currentColor' : 'none',
    stroke: 'currentColor',
    // ⚠ A filled shape still gets the stroke. Without it a 3 px slot and a 3 px
    // stroked bar beside it are different weights, which is exactly what § F-34
    // means by "a glyph that mixes stroke weights reads as a different icon".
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
          {...(primitive.radius === undefined ? {} : { rx: primitive.radius })}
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

export function Glyph({ name, size = 20 }: { name: GlyphName; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${GRID} ${GRID}`}
      aria-hidden="true"
      focusable="false"
      data-glyph={name}
    >
      {GLYPHS[name].map(draw)}
    </svg>
  );
}
