/**
 * ⛔⛔ THE FREALLY PLOT KIT — ITS REACT LAYER. The kit's pieces as React components, drawn from
 * `../core/plot.js` (the geometry and the inks) in `../css/plot.css`'s classes. An app that is
 * not React leaves this layer out and draws the same markup itself (the README has it).
 *
 * Plain JavaScript on `createElement`, so it needs no JSX transform and no TypeScript of its
 * app's; `plot-react.d.ts` types it. ⛔ Synced, never edited (`check-plot-kit.mjs`).
 *
 * Every piece draws only what it is given: no value, nothing drawn.
 */

import { createElement as h, useId } from 'react';

import {
  barsAcross,
  barsAcrossHeight,
  barsUp,
  inkDefs,
  inkId,
  inkUrl,
  ladderCellY,
  ladderCells,
  lineThrough,
  meterCells,
  ringArc,
  waveLayers,
  waveX,
} from '../core/plot.js';

/** A plot's own prefix for its ink ids, stable across renders and unique on the page. */
export function usePlotInks() {
  // React's ids carry colons, which `url(#…)` reads as part of a selector: none is kept.
  return `plot${useId().replace(/[^a-zA-Z0-9]/g, '')}`;
}

/** `data-testid` only where one is given. */
const tested = (testId) => (testId === undefined ? {} : { 'data-testid': testId });

/**
 * THE SCREEN: the glass a picture is drawn on, its title and live figures on its head, and a
 * sentence for a reader in place of the drawing (`label`).
 * `accent` sets the screen's own ink (any CSS colour, a `var(--…)` of the app's).
 */
export function Screen({
  title,
  label,
  readouts = [],
  legend,
  size = 'large',
  held = false,
  heldWord,
  fit,
  accent,
  testId,
  className,
  children,
}) {
  return h(
    'figure',
    {
      className: className === undefined ? 'plot-screen' : `plot-screen ${className}`,
      'data-size': size,
      'data-held': held ? 'true' : 'false',
      'data-fit': fit,
      'aria-label': label,
      style: accent === undefined ? undefined : { '--plot-accent': accent },
      ...tested(testId),
    },
    size === 'large' &&
      h(
        'div',
        { className: 'plot-head' },
        h(
          'span',
          { className: 'plot-title' },
          h('span', { className: 'plot-led', 'aria-hidden': 'true' }),
          title,
        ),
        legend,
        held &&
          heldWord !== undefined &&
          h('span', { className: 'plot-title', ...tested(testId && `${testId}-held`) }, heldWord),
        h(
          'dl',
          { className: 'plot-readouts' },
          readouts.map((readout) =>
            h(
              'div',
              { key: readout.key, className: 'plot-readout' },
              h('dt', null, readout.label),
              h('dd', { dir: 'ltr', ...tested(testId && `${testId}-${readout.key}`) }, readout.value),
            ),
          ),
        ),
      ),
    children,
  );
}

/** THE PLOT: the SVG a picture is drawn in, `width` by `height` in its own units. */
export function Plot({ width, height, testId, children }) {
  return h(
    'svg',
    {
      className: 'plot',
      viewBox: `0 0 ${String(width)} ${String(height)}`,
      'aria-hidden': 'true',
      ...tested(testId),
    },
    children,
  );
}

/**
 * THE PLOT'S INKS: the gradients its shapes are filled from (`inkDefs`). `inks` is the plot's
 * prefix (`usePlotInks()`); a shape names one with `inkUrl(inks, 'body')`.
 */
export function Inks({ inks, top, foot, centre, zero, soft }) {
  return h(
    'defs',
    null,
    inkDefs(inks, { top, foot, centre, zero, soft }).map((ink) =>
      h(
        'linearGradient',
        { key: ink.kind, id: ink.id, gradientUnits: 'userSpaceOnUse', x1: 0, y1: ink.y1, x2: 0, y2: ink.y2 },
        ink.stops.map((stop, at) =>
          h('stop', {
            key: String(at),
            offset: stop.offset,
            className: 'plot-fade',
            'data-kind': stop.kind,
            'data-at': stop.at,
          }),
        ),
      ),
    ),
  );
}

/** THE ROWS across a plot and their figures in the gutter: one line a row, the line at 0 solid. */
export function Rows({ rows, x0, width, gutter = 0, testId = 'plot-rows' }) {
  return h(
    'g',
    { className: 'plot-grid', ...tested(testId) },
    rows.map((row) =>
      h(
        'g',
        { key: row.text },
        h('line', { x1: x0, y1: row.y, x2: x0 + width, y2: row.y, 'data-zero': row.zero }),
        gutter > 0 &&
          h(
            'text',
            { x: gutter - 6, y: row.y + 4, textAnchor: 'end', className: 'plot-grid-text' },
            row.text,
          ),
      ),
    ),
  );
}

/** THE UPRIGHTS behind a plot: a faint line up from each mark of the ruler that keeps its words. */
export function Uprights({ xs, x0, height, testId = 'plot-uprights' }) {
  return h(
    'g',
    { className: 'plot-grid', 'data-axis': 'across', ...tested(testId) },
    xs.map((x, at) =>
      h('line', { key: `${String(x)}-${String(at)}`, x1: x0 + x, y1: 0, x2: x0 + x, y2: height }),
    ),
  );
}

/**
 * THE RULER under a plot: its base line, a tick at each mark, and the words that fit
 * (`mark.labelled`), the first and the last held inside the plot's ends.
 */
export function Ruler({ marks, x0, y, width, testId = 'plot-ruler' }) {
  return h(
    'g',
    tested(testId),
    h('line', { x1: x0, y1: y + 0.5, x2: x0 + width, y2: y + 0.5, className: 'plot-ruler-base' }),
    marks.map((mark) => {
      const x = x0 + mark.x;
      const anchor = mark.x < 14 ? 'start' : mark.x > width - 14 ? 'end' : 'middle';
      return h(
        'g',
        { key: String(mark.value) },
        h('line', { x1: x, y1: y, x2: x, y2: y + 4, className: 'plot-ruler-tick' }),
        mark.labelled &&
          mark.text !== undefined &&
          h('text', { x, y: y + 17, textAnchor: anchor, className: 'plot-ruler-text' }, mark.text),
      );
    }),
  );
}

/**
 * A SHAPE, drawn: its light back to front (`fills`: each a path and the ink it is filled
 * from), then its lit line through `points` over it. Nothing for fewer than two points.
 */
export function Shape({ points, fills = [], line, weight, kind, testId }) {
  const top = line ?? lineThrough(points);
  if (top === '') return null;
  return h(
    'g',
    tested(testId),
    fills
      .filter((fill) => fill.d !== '')
      .map((fill, at) =>
        h('path', {
          key: fill.part ?? String(at),
          d: fill.d,
          className: 'plot-fill',
          'data-part': fill.part,
          fill: fill.ink,
        }),
      ),
    h('path', { d: top, className: 'plot-line', 'data-weight': weight, 'data-kind': kind }),
  );
}

/** THE VALUE NOW, as a lit dot at (`x`, `y`). */
export function Now({ x, y, r = 4, testId }) {
  return h('circle', { className: 'plot-now', cx: x, cy: y, r, ...tested(testId) });
}

/**
 * A LADDER of cells lit from the foot, `height` tall at `x`: `share` (0 to 1) lights them, or
 * `db` (a level, dBFS) where it is a level meter's. Its top `hot` cells warn.
 */
export function Ladder({ x, height, share, db, hot = 2, width = 6, testId = 'plot-ladder' }) {
  const { count, lit } = db === undefined ? ladderCells(height, share ?? null) : meterCells(height, db);
  return h(
    'g',
    { 'data-lit': lit, ...tested(testId) },
    Array.from({ length: count }, (_, at) =>
      h('rect', {
        key: String(at),
        x,
        y: ladderCellY(height, at),
        width,
        height: 4,
        rx: 1,
        className: 'plot-cell',
        'data-lit': at < lit ? 'true' : 'false',
        'data-hot': at >= count - hot ? 'true' : 'false',
      }),
    ),
  );
}

/** What the screen says in place of a drawing: `words`, in the middle of a `width` by `height` plot. */
export function Waiting({ width, height, words, testId }) {
  return h(
    Plot,
    { width, height, testId },
    h('text', { x: width / 2, y: height / 2, textAnchor: 'middle', className: 'plot-waiting' }, words),
  );
}

/**
 * BARS STANDING on the foot: each the accent's light (`inks`' `body`), its top a lit line.
 * `y` is the scale (`countScale(…).y`).
 */
export function BarsUp({ values, x0, width, foot, y, inks, gap, testId = 'plot-bars' }) {
  return h(
    'g',
    tested(testId),
    barsUp(values, x0, width, foot, y, gap).map((bar) =>
      h(
        'g',
        { key: String(bar.at), 'data-at': bar.at },
        h('rect', {
          x: bar.x,
          y: bar.y,
          width: bar.width,
          height: bar.height,
          rx: Math.min(2, bar.width / 2),
          className: 'plot-column',
          fill: inkUrl(inks, 'body'),
        }),
        h('line', {
          x1: bar.x + 1,
          y1: bar.y,
          x2: bar.x + bar.width - 1,
          y2: bar.y,
          className: 'plot-column-top',
        }),
      ),
    ),
  );
}

/** BARS LYING across the plot: each an unlit track with its lit run over it. */
export function BarsAcross({ values, x0, width, top, most, row, gap, testId = 'plot-bars' }) {
  return h(
    'g',
    tested(testId),
    barsAcross(values, x0, width, top, most, row, gap).map((bar) =>
      h(
        'g',
        { key: String(bar.at), 'data-at': bar.at, 'data-share': bar.share },
        h('rect', { x: bar.x, y: bar.y, width, height: bar.height, rx: bar.height / 2, className: 'plot-track' }),
        bar.width > 0 &&
          h('rect', {
            x: bar.x,
            y: bar.y,
            width: Math.max(bar.height, bar.width),
            height: bar.height,
            rx: bar.height / 2,
            className: 'plot-run',
          }),
      ),
    ),
  );
}

/** How tall `count` lying bars stand: `barsAcrossHeight`, here for a caller sizing its plot. */
export { barsAcrossHeight };

/**
 * A PROGRESS RING: its unlit circle and its lit arc through `share` (0 to 1), `stroke` px thick,
 * with what stands at its heart (`children`: a figure).
 */
export function Ring({ cx, cy, r, share, stroke = 6, testId, children }) {
  const arc = ringArc(cx, cy, r, share);
  return h(
    'g',
    tested(testId),
    h('circle', { cx, cy, r, className: 'plot-ring-track', strokeWidth: stroke }),
    arc !== '' && h('path', { d: arc, className: 'plot-ring', strokeWidth: stroke }),
    children,
  );
}

/**
 * A WAVEFORM IN DEPTH (`waveLayers`): the band between each slice's lowest and highest sample
 * (`lows`, `highs`) a soft halo, the loudness inside it (`body`) a bright body lit from the
 * centre line, a fine lit edge along its top and its foot. With
 * `played` (0 to 1) the whole wave is drawn matte and its played part lit over it, the playhead
 * where that part ends; without it the whole wave is lit. ⚠ The plot's inks need its centre
 * line: `<Inks … centre={mid} />` (the `core` ink).
 */
export function Wave({ highs, lows, body, x0, width, mid, half, played, inks, testId }) {
  const whole = waveLayers(highs, lows, x0, width, mid, half, { body });
  if (whole.peak === '') return null;
  const share = played === undefined || played === null ? null : played;
  const lit =
    share === null ? whole : waveLayers(highs, lows, x0, width, mid, half, { body, from: 0, to: share });
  const layers = (drawn, part) =>
    drawn.peak !== '' &&
    h(
      'g',
      { key: part, 'data-part': part },
      h('path', { d: drawn.peak, className: 'plot-wave-peak', 'data-part': part }),
      drawn.body !== '' &&
        h('path', {
          d: drawn.body,
          className: 'plot-wave-body',
          'data-part': part,
          fill: part === 'rest' ? undefined : inkUrl(inks, 'core'),
        }),
      h('path', { d: drawn.top, className: 'plot-wave-edge', 'data-part': part }),
      h('path', { d: drawn.foot, className: 'plot-wave-edge', 'data-part': part }),
    );
  return h(
    'g',
    tested(testId),
    h('line', { x1: x0, y1: mid, x2: x0 + width, y2: mid, className: 'plot-centre' }),
    share !== null && layers(whole, 'rest'),
    layers(lit, 'played'),
    share !== null &&
      h('line', {
        x1: waveX(share, x0, width),
        y1: mid - half,
        x2: waveX(share, x0, width),
        y2: mid + half,
        className: 'plot-playhead',
      }),
  );
}

export { inkId, inkUrl };
