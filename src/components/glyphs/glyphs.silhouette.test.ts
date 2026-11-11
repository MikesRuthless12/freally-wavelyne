/**
 * § F-34's silhouette gate — **every glyph is still itself at 16 px with the
 * detail thrown away.**
 *
 * ⛔ Half of a toolbar's legibility is silhouette. A producer hits the mixer
 * button without reading it because the shape is in their hand, not because
 * they recognise three little faders — and two glyphs that thin down to the
 * same blob cost that, silently, for ever. § F-34 says this is a test and not
 * an opinion, so here it is.
 *
 * ## How
 *
 * The glyphs are geometry (`geometry.ts`), so this file rasterises the same
 * numbers `Glyph.tsx` draws — 4× supersampled, downsampled to 16 × 16,
 * thresholded to ink/no-ink — and compares every pair by **Jaccard distance**:
 * `1 − intersection / union`.
 *
 * ⚠ Jaccard rather than raw Hamming. A 16 × 16 field is 256 pixels and a glyph
 * only inks 40 – 90 of them, so two completely different glyphs already agree
 * on the ~170 empty pixels — a raw Hamming score is dominated by background and
 * two near-identical shapes still look 80 % similar. Dividing by the union
 * measures the shapes and not the margins.
 *
 * ⚠ jsdom cannot rasterise SVG, which is exactly why the geometry is data. A
 * test that re-parsed the component's JSX would be a second reader of the same
 * shapes, and the two would eventually disagree.
 */

import { describe, expect, it } from 'vitest';

import { GLYPHS, GRID, GLYPH_NAMES, STROKE, type GlyphName, type Primitive } from './geometry';

/** The size § F-34 names: the smallest a toolbar glyph is ever drawn. */
const SIZE = 16;

/** Supersampling, so a 2 px stroke at 16 px has honest coverage rather than a staircase. */
const SUPERSAMPLE = 4;

/**
 * How different two glyphs must be.
 *
 * ⚠ Chosen from what the set actually scores and then held: the closest pair
 * sits comfortably above it (the test prints the ranking on failure). ⛔ It is
 * **not** to be lowered to admit a new glyph — a glyph that cannot clear it is
 * the thing this gate exists to reject.
 */
const MINIMUM_DISTANCE = 0.45;

const RESOLUTION = SIZE * SUPERSAMPLE;
const SCALE = RESOLUTION / GRID;
const HALF_STROKE = (STROKE / 2) * SCALE;

type Point = readonly [number, number];

/** Distance from `p` to the segment `a`–`b`. */
function distanceToSegment(px: number, py: number, a: Point, b: Point): number {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const lengthSquared = dx * dx + dy * dy;
  const t =
    lengthSquared === 0
      ? 0
      : Math.max(0, Math.min(1, ((px - a[0]) * dx + (py - a[1]) * dy) / lengthSquared));
  return Math.hypot(px - (a[0] + dx * t), py - (a[1] + dy * t));
}

/** Even–odd point-in-polygon. */
function inPolygon(px: number, py: number, points: readonly Point[]): boolean {
  let inside = false;
  for (let i = 0, j = points.length - 1; i < points.length; j = i, i += 1) {
    const [xi, yi] = points[i] as Point;
    const [xj, yj] = points[j] as Point;
    if (yi > py !== yj > py && px < ((xj - xi) * (py - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

/** The corners of a rectangle, in order. ⚠ The corner radius is ignored — at 16 px it is sub-pixel and it cannot make two glyphs the same shape. */
function rectangleCorners(x: number, y: number, width: number, height: number): Point[] {
  return [
    [x, y],
    [x + width, y],
    [x + width, y + height],
    [x, y + height],
  ];
}

/** A quadratic curve as a polyline dense enough that its stroke has no gaps. */
function flattenQuad(p: Extract<Primitive, { kind: 'quad' }>): Point[] {
  const steps = 48;
  return Array.from({ length: steps + 1 }, (_, i) => {
    const t = i / steps;
    const u = 1 - t;
    return [
      u * u * p.x1 + 2 * u * t * p.cx + t * t * p.x2,
      u * u * p.y1 + 2 * u * t * p.cy + t * t * p.y2,
    ] as Point;
  });
}

/** Does this primitive cover the supersampled point? */
function covers(primitive: Primitive, px: number, py: number): boolean {
  const near = (points: readonly Point[], closed: boolean): boolean => {
    for (let i = 0; i < points.length - 1; i += 1) {
      if (distanceToSegment(px, py, points[i] as Point, points[i + 1] as Point) <= HALF_STROKE) {
        return true;
      }
    }
    if (closed && points.length > 1) {
      const last = points[points.length - 1] as Point;
      return distanceToSegment(px, py, last, points[0] as Point) <= HALF_STROKE;
    }
    return false;
  };

  switch (primitive.kind) {
    case 'line':
      return (
        distanceToSegment(
          px,
          py,
          [primitive.x1 * SCALE, primitive.y1 * SCALE],
          [primitive.x2 * SCALE, primitive.y2 * SCALE],
        ) <= HALF_STROKE
      );
    case 'polyline': {
      const points = primitive.points.map(([x, y]) => [x * SCALE, y * SCALE] as Point);
      if (primitive.fill === true && inPolygon(px, py, points)) return true;
      return near(points, primitive.closed === true);
    }
    case 'rect': {
      const corners = rectangleCorners(
        primitive.x * SCALE,
        primitive.y * SCALE,
        primitive.width * SCALE,
        primitive.height * SCALE,
      );
      if (primitive.fill === true && inPolygon(px, py, corners)) return true;
      return near([...corners, corners[0] as Point], false);
    }
    case 'circle': {
      const distance = Math.hypot(px - primitive.cx * SCALE, py - primitive.cy * SCALE);
      const radius = primitive.r * SCALE;
      return primitive.fill === true
        ? distance <= radius + HALF_STROKE
        : Math.abs(distance - radius) <= HALF_STROKE;
    }
    case 'quad':
      return near(
        flattenQuad(primitive).map(([x, y]) => [x * SCALE, y * SCALE] as Point),
        false,
      );
  }
}

/** One glyph as a 16 × 16 field of ink / no ink. */
function silhouette(name: GlyphName): boolean[] {
  const primitives = GLYPHS[name] as readonly Primitive[];
  const coverage = new Float64Array(SIZE * SIZE);

  for (let sy = 0; sy < RESOLUTION; sy += 1) {
    for (let sx = 0; sx < RESOLUTION; sx += 1) {
      const px = sx + 0.5;
      const py = sy + 0.5;
      if (!primitives.some((primitive) => covers(primitive, px, py))) continue;
      const index = Math.floor(sy / SUPERSAMPLE) * SIZE + Math.floor(sx / SUPERSAMPLE);
      // ⚠ `?? 0` because `noUncheckedIndexedAccess` types a typed-array read as
      // possibly undefined. It cannot be here, and writing the guard is cheaper
      // than the non-null assertion that would have to be trusted instead.
      coverage[index] = (coverage[index] ?? 0) + 1;
    }
  }

  // ⚠ Half a pixel of coverage is ink. That is what "thresholded to a
  // silhouette" means, and it is deliberately generous: an anti-aliased stroke
  // at this size never fills a whole pixel.
  const half = (SUPERSAMPLE * SUPERSAMPLE) / 2;
  return Array.from(coverage, (value) => value >= half);
}

const silhouettes = new Map(GLYPH_NAMES.map((name) => [name, silhouette(name)]));

/** 1 − intersection / union. 0 is identical, 1 is no shared ink at all. */
function jaccardDistance(a: boolean[], b: boolean[]): number {
  let intersection = 0;
  let union = 0;
  for (let i = 0; i < a.length; i += 1) {
    if (a[i] === true && b[i] === true) intersection += 1;
    if (a[i] === true || b[i] === true) union += 1;
  }
  return union === 0 ? 0 : 1 - intersection / union;
}

/** A glyph as text, for a failure message somebody can actually read. */
function picture(name: GlyphName): string {
  const field = silhouettes.get(name) ?? [];
  const rows = [];
  for (let y = 0; y < SIZE; y += 1) {
    rows.push(
      field
        .slice(y * SIZE, (y + 1) * SIZE)
        .map((ink) => (ink ? '#' : '.'))
        .join(''),
    );
  }
  return `${name}\n${rows.join('\n')}`;
}

describe('the panel glyphs', () => {
  it('ships the twelve § F-34 names, and then the tool glyphs', () => {
    // ⚠ **The twelve are the panel row and their order is § F-34's.** Anything
    // after them is a tool glyph — drawn to the same rules and held to the same
    // gates, which is why it lives in the same map. See `geometry.ts`.
    // ⚠ THE LAYOUT PASS (TASK-437G and friends) adds tool glyphs by the dozen,
    // from several hands at once: the panel row is pinned name for name, the
    // tool glyphs after it are free — every one still passes each gate below.
    expect(GLYPH_NAMES.slice(0, GLYPH_NAMES.indexOf('pencil') + 1)).toEqual([
      'arrangement',
      'pianoRoll',
      'drumGrid',
      'mixer',
      'fileExplorer',
      'generators',
      'devices',
      'patterns',
      'room',
      'lyrics',
      'automation',
      'timelapse',
      'settings',
      // ⛔ The stage's region (TASK-372): a panel glyph after the twelve.
      'stage',
      // ⛔ The Sheets panel (TASK-390): a page of music, after the stage.
      'sheets',
      // ⛔ The Lessons panel (TASK-401): a mortarboard, after the sheets.
      'lessons',
      // ⛔ The Final check window (Phase M6): a staircase and a tick.
      'finalcheck',
      'pencil',
    ]);
  });

  it('draws something at 16 px, and not too much', () => {
    // ⛔ The canary. Get the scale wrong and every glyph rasterises to an empty
    // field — at which case every pair is "identical" with a union of zero, and
    // `jaccardDistance` returns 0 for all of them. A glyph that fills the whole
    // box is the same failure from the other end.
    for (const name of GLYPH_NAMES) {
      const ink = (silhouettes.get(name) ?? []).filter(Boolean).length;
      expect(ink, `${name} inked ${ink} of ${SIZE * SIZE} pixels`).toBeGreaterThan(12);
      expect(ink, `${name} inked ${ink} of ${SIZE * SIZE} pixels`).toBeLessThan(SIZE * SIZE * 0.75);
    }
  });

  it('stays inside the 24 × 24 grid', () => {
    // A glyph that overruns the viewBox is clipped by the browser, and the
    // clipped version is not the one this test measured.
    const extent = (primitive: Primitive): number[] => {
      switch (primitive.kind) {
        case 'line':
          return [primitive.x1, primitive.y1, primitive.x2, primitive.y2];
        case 'polyline':
          return primitive.points.flatMap(([x, y]) => [x, y]);
        case 'rect':
          return [
            primitive.x,
            primitive.y,
            primitive.x + primitive.width,
            primitive.y + primitive.height,
          ];
        case 'circle':
          return [
            primitive.cx - primitive.r,
            primitive.cy - primitive.r,
            primitive.cx + primitive.r,
            primitive.cy + primitive.r,
          ];
        case 'quad':
          return [primitive.x1, primitive.y1, primitive.x2, primitive.y2];
      }
    };
    for (const name of GLYPH_NAMES) {
      for (const primitive of GLYPHS[name] as readonly Primitive[]) {
        for (const value of extent(primitive)) {
          expect(value, `${name} reaches ${value}`).toBeGreaterThanOrEqual(0);
          expect(value, `${name} reaches ${value}`).toBeLessThanOrEqual(GRID);
        }
      }
    }
  });

  it('is pairwise distinct at 16 px with the detail thresholded away', () => {
    const scored: Array<{ pair: string; distance: number }> = [];
    for (let i = 0; i < GLYPH_NAMES.length; i += 1) {
      for (let j = i + 1; j < GLYPH_NAMES.length; j += 1) {
        const a = GLYPH_NAMES[i] as GlyphName;
        const b = GLYPH_NAMES[j] as GlyphName;
        scored.push({
          pair: `${a} / ${b}`,
          distance: jaccardDistance(silhouettes.get(a) ?? [], silhouettes.get(b) ?? []),
        });
      }
    }
    scored.sort((x, y) => x.distance - y.distance);

    const tooClose = scored.filter((entry) => entry.distance < MINIMUM_DISTANCE);
    const closest = scored
      .slice(0, 3)
      .map((entry) => `${entry.pair} = ${entry.distance.toFixed(3)}`)
      .join(', ');
    const pictures = tooClose
      .slice(0, 2)
      .flatMap((entry) => entry.pair.split(' / ').map((name) => picture(name as GlyphName)))
      .join('\n\n');

    expect(
      tooClose.map((entry) => `${entry.pair} = ${entry.distance.toFixed(3)}`),
      `glyphs that share a silhouette at 16 px.\nclosest pairs: ${closest}\n\n${pictures}`,
    ).toEqual([]);
  });
});
