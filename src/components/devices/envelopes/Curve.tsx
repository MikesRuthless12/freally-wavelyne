/**
 * ⛔⛔ **AN ENVELOPE'S CURVE, TO DRAW BY HAND** — TASK-378, stage 2.
 *
 * ▶ Freally Handscore's `Curve`, merged: the shape drawn over the face's dark
 * field, its points to drag, a diamond on each segment to bend it, the held
 * point marked and the loop shaded, and the other shape (A or B) faint behind.
 *
 * - Drag a point (Shift: a quarter as far; snapped to the grid unless Snap is
 *   off); drag a diamond up or down to bend its segment; double-click the field
 *   to add a point, a point to take it away.
 * - From the keyboard: Tab and Shift+Tab choose a point (past the last or the
 *   first, the focus moves on), the arrows move it (Shift: finer), Enter adds
 *   one after it, Delete takes it away.
 *
 * ⛔ **Every move previews (`onShape(shape, false)`) and only a gesture's end is
 * kept (`onShape(shape, true)`)** — one `device_draw_envelope`, one undo step,
 * never one per pointermove. ⚠ A press that moved nothing keeps nothing: a
 * click on a point chooses it and must not turn the `Shape` control to *Drawn*.
 *
 * ⚠ Handscore's live dots are not here: they rode its song clock, and a voice's
 * envelope in Wavelyne is the face's trace above, run by the runtime itself.
 */

import { useRef, type PointerEvent } from 'react';

import type { ShapeView } from '../../../bindings/ShapeView';

import {
  addPoint,
  bendSegment,
  length,
  moments,
  movePoint,
  MS_PER_BEAT,
  outline,
  removePoint,
  valueAt,
} from './shape';

/** The drawing's own size; the SVG scales it to its box. */
const W = 800;
const H = 220;
const PAD = 14;

interface CurveProps {
  /** Which envelope, for the test ids. */
  readonly kind: string;
  readonly label: string;
  readonly shape: ShapeView;
  /** The other shape of the morph, drawn faint (or none). */
  readonly other: ShapeView | null;
  /** The envelope's Tempo Lock: the grid is a sixteenth of a beat. */
  readonly sync: boolean;
  readonly zoom: number;
  readonly snap: boolean;
  readonly selected: number | null;
  readonly onSelect: (i: number | null) => void;
  readonly onShape: (shape: ShapeView, done: boolean) => void;
}

/** A press being dragged: where it started, and the shape it is making. */
interface Held {
  readonly mode: 'point' | 'bend';
  readonly i: number;
  readonly x: number;
  readonly y: number;
  readonly from: ShapeView;
  shape: ShapeView;
  moved: boolean;
}

export function Curve({
  kind,
  label,
  shape,
  other,
  sync,
  zoom,
  snap,
  selected,
  onSelect,
  onShape,
}: CurveProps) {
  const svg = useRef<SVGSVGElement>(null);
  const held = useRef<Held | null>(null);

  // The time the field shows (ms): the shape and a little room after it, at the zoom.
  const visible =
    Math.max(length(shape) * 1.15, other ? length(other) * 1.15 : 0, sync ? 4 * MS_PER_BEAT : 500) /
    zoom;
  /** The grid a snapped move lands on, in ms: a sixteenth of a beat tempo-locked. */
  const grid = sync ? MS_PER_BEAT / 16 : visible > 4000 ? 50 : 10;
  const x = (t: number) => PAD + (t / visible) * (W - 2 * PAD);
  const y = (v: number) => H - PAD - v * (H - 2 * PAD);
  const at = moments(shape);
  const path = (s: ShapeView) =>
    outline(s)
      .map(([t, v], i) => `${i === 0 ? 'M' : 'L'}${x(t).toFixed(1)},${y(v).toFixed(1)}`)
      .join(' ');
  /** The shape's own line, drawn twice: filled down to zero, and as the stroke over it. */
  const line = path(shape);

  /** The drawing's units per CSS pixel, along each axis. */
  const scale = () => {
    const rect = svg.current?.getBoundingClientRect();
    return rect && rect.width > 0 && rect.height > 0
      ? { sx: W / rect.width, sy: H / rect.height }
      : { sx: 1, sy: 1 };
  };
  const snapped = (time: number, level: number, fine: boolean): [number, number] =>
    snap && !fine ? [Math.round(time / grid) * grid, Math.round(level * 20) / 20] : [time, level];

  const down = (event: PointerEvent<SVGElement>, mode: 'point' | 'bend', i: number) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    // ⚠ Captured by the point itself, so a drag that leaves the small circle
    // still follows the pointer, and a double-click still lands on it.
    event.currentTarget.setPointerCapture(event.pointerId);
    onSelect(i);
    held.current = {
      mode,
      i,
      x: event.clientX,
      y: event.clientY,
      from: shape,
      shape,
      moved: false,
    };
  };
  const move = (event: PointerEvent<SVGSVGElement>) => {
    const h = held.current;
    if (!h) return;
    const p = h.from.points[h.i];
    if (p === undefined) return;
    const { sx, sy } = scale();
    const pace = event.shiftKey ? 0.25 : 1;
    const dx = ((event.clientX - h.x) * sx * pace) / (W - 2 * PAD);
    const dy = ((h.y - event.clientY) * sy * pace) / (H - 2 * PAD);
    if (h.mode === 'point') {
      const [time, level] = snapped(p.time + dx * visible, p.level + dy, event.shiftKey);
      h.shape = movePoint(h.from, h.i, time, level);
    } else {
      // Up bends the segment slow-then-fast, down fast-then-slow.
      h.shape = bendSegment(h.from, h.i, p.tension + dy * 2);
    }
    h.moved = true;
    onShape(h.shape, false);
  };
  const up = () => {
    const h = held.current;
    if (!h) return;
    held.current = null;
    if (h.moved) onShape(h.shape, true);
  };

  /** Where a pointer is, in the shape's time (ms) and level. */
  const fieldAt = (clientX: number, clientY: number) => {
    const rect = svg.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return { t: 0, v: 0 };
    const px = ((clientX - rect.left) / rect.width) * W;
    const py = ((clientY - rect.top) / rect.height) * H;
    return {
      t: Math.max(0, ((px - PAD) / (W - 2 * PAD)) * visible),
      v: Math.min(1, Math.max(0, (H - PAD - py) / (H - 2 * PAD))),
    };
  };

  /** A finished edit kept, and the point to choose after it. */
  const keep = (next: ShapeView | null, choose?: number | null) => {
    if (!next) return;
    onShape(next, true);
    if (choose !== undefined) onSelect(choose);
  };

  return (
    <svg
      ref={svg}
      className="wavelyne-envelope-curve"
      viewBox={`0 0 ${W} ${H}`}
      role="application"
      aria-label={label}
      tabIndex={0}
      data-testid={`envelope-curve-${kind}`}
      onPointerMove={move}
      onPointerUp={up}
      onPointerCancel={up}
      onDoubleClick={(event) => {
        if ((event.target as Element).closest('[data-point]')) return;
        const { t, v } = fieldAt(event.clientX, event.clientY);
        const added = addPoint(shape, t, v);
        if (added) {
          const index = moments(added).findIndex((m) => Math.abs(m - t) < 1e-6);
          keep(added, index === -1 ? null : index);
        }
      }}
      onKeyDown={(event) => {
        if (event.altKey || event.ctrlKey || event.metaKey) return;
        const n = shape.points.length;
        const i = selected ?? -1;
        const fine = event.shiftKey;
        if (event.key === 'Tab') {
          // From none, the first (Shift: the last); past either end, the focus moves on.
          const next = i < 0 ? (fine ? n - 1 : 0) : i + (fine ? -1 : 1);
          if (next < 0 || next >= n) return;
          event.preventDefault();
          onSelect(next);
        } else if (event.key.startsWith('Arrow') && i >= 0) {
          event.preventDefault();
          const p = shape.points[i];
          if (p === undefined) return;
          const step = fine ? grid / 4 : grid;
          const level = fine ? 0.01 : 0.05;
          const moves: Record<string, [number, number]> = {
            ArrowLeft: [-step, 0],
            ArrowRight: [step, 0],
            ArrowUp: [0, level],
            ArrowDown: [0, -level],
          };
          const [dt, dl] = moves[event.key] ?? [0, 0];
          const next = movePoint(shape, i, p.time + dt, p.level + dl);
          // ⚠ A point already against its bound does not move, and keeps nothing.
          if (next.points[i]?.time !== p.time || next.points[i]?.level !== p.level) keep(next);
        } else if (event.key === 'Enter') {
          event.preventDefault();
          const from = i >= 0 ? (at[i] ?? 0) : 0;
          const to = i + 1 < n ? (at[i + 1] ?? from) : from + grid * 8;
          const t = (from + to) / 2;
          keep(addPoint(shape, t, valueAt(shape, t)), i + 1);
        } else if ((event.key === 'Delete' || event.key === 'Backspace') && i >= 0) {
          event.preventDefault();
          keep(removePoint(shape, i), Math.max(0, i - 1));
        }
      }}
    >
      <rect className="wavelyne-envelope-field" x="0" y="0" width={W} height={H} rx="10" />
      {Array.from({ length: 5 }, (_, k) => (
        <line
          key={k}
          className="wavelyne-envelope-grid"
          x1={PAD}
          x2={W - PAD}
          y1={y(k / 4)}
          y2={y(k / 4)}
        />
      ))}
      {shape.loopStart !== null && shape.sustain !== null && (
        <rect
          className="wavelyne-envelope-loop"
          x={x(at[shape.loopStart] ?? 0)}
          y={PAD}
          width={Math.max(0, x(at[shape.sustain] ?? 0) - x(at[shape.loopStart] ?? 0))}
          height={H - 2 * PAD}
          data-testid={`envelope-loop-${kind}`}
        />
      )}
      {shape.sustain !== null && (
        <line
          className="wavelyne-envelope-sustain"
          x1={x(at[shape.sustain] ?? 0)}
          x2={x(at[shape.sustain] ?? 0)}
          y1={PAD}
          y2={H - PAD}
        />
      )}
      {other && <path className="wavelyne-envelope-other" d={path(other)} />}
      <path
        className="wavelyne-envelope-fill"
        d={`${line} L${x(length(shape))},${y(0)} L${x(0)},${y(0)} Z`}
      />
      <path className="wavelyne-envelope-line" d={line} data-testid={`envelope-path-${kind}`} />
      {shape.points.map((p, i) => {
        if (p.time <= 0 || p.bend === 'step') return null;
        const from = i === 0 ? 0 : (at[i - 1] ?? 0);
        const mid = from + p.time / 2;
        const cx = x(mid);
        const cy = y(valueAt(shape, mid));
        return (
          <rect
            key={`bend-${i}`}
            className="wavelyne-envelope-bend"
            x={cx - 5}
            y={cy - 5}
            width="10"
            height="10"
            transform={`rotate(45 ${cx} ${cy})`}
            data-bend={i}
            data-testid={`envelope-bend-${kind}-${i}`}
            onPointerDown={(event) => down(event, 'bend', i)}
          />
        );
      })}
      {shape.points.map((p, i) => (
        <circle
          key={`point-${i}`}
          className="wavelyne-envelope-point"
          cx={x(at[i] ?? 0)}
          cy={y(p.level)}
          r={selected === i ? 8 : 6}
          data-point={i}
          data-selected={selected === i}
          data-sustain={shape.sustain === i}
          data-testid={`envelope-point-${kind}-${i}`}
          onPointerDown={(event) => down(event, 'point', i)}
          onDoubleClick={(event) => {
            event.stopPropagation();
            keep(removePoint(shape, i), null);
          }}
        />
      ))}
    </svg>
  );
}
