/**
 * ⛔⛔ **THE CURVE EDITOR — THE HEART OF WAVELYNE SHAPER'S FACE** — TASK-654.
 *
 * - **The curve** is the device's own table (`shaper_curve_trace`), so the line drawn is the line
 *   the engine plays, jumps and all; the points over it are the ones the device keeps.
 * - **Move points**: a press on the graph adds a point (snapped to the grid when snap is on) and
 *   drags it; a point drags in time between its neighbours and up and down; a double press takes it
 *   away. The diamond half way along each segment bends it (its tension).
 * - **Select a stretch**: drag across the graph; drag inside it to move what it holds.
 * - **The three pens**: drag from where the shape starts to where it ends.
 * - **The playhead** is the engine's own phase, where the engine reports one.
 *
 * ⛔ **Every gesture is one undo step**: it is drawn while it moves (`onDraft`) and written once,
 * when it ends (`onCommit`, `onPen`, `onSelectionMove`). Keys held down write once they stop.
 *
 * ⚠ **For the unification task**: Wavelyne Wavetable's face draws curves too (its
 * `wavetable/ShapePad.tsx` and `MsegEditor.tsx`), which were not in this face's base. This is the
 * shaper's own pad until that task folds the two into one drawn-curve editor; its arithmetic is
 * apart (`curveMath.ts`) so the fold can take it whole.
 *
 * ⚠ The time axis runs left to right in every language (`dir="ltr"`), as the roll's does. The
 * cursors that mean something — a crosshair for drawing, a grab for a point, up-and-down for a
 * bend — are the system's, from the stylesheet, never inline.
 */

import {
  useEffect,
  useId,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from 'react';
import { useTranslation } from 'react-i18next';

import type { ShaperPen } from '../../../bindings/ShaperPen';
import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import { usePlotInks } from '../look/parts';
import { PlotInks } from '../look/Pictures';
import {
  bends,
  insertPoint,
  movePoint,
  percent,
  removePoint,
  snapX,
  traceAt,
  tracePath,
  unit,
  withTension,
} from './curveMath';

/** ⛔ What a press on the graph does. */
export type EditorMode = 'edit' | 'select' | 'line' | 'arc' | 'sCurve';

/** A stretch of the cycle, 0 → 1. */
export interface Span {
  readonly from: number;
  readonly to: number;
}

/** The drawing's box: wide, as a cycle reads. */
const WIDE = 1000;
const TALL = 400;
/** ⚠ How long keys must rest before what they moved is written, ms. */
export const KEYS_SETTLE_MS = 400;

interface Props {
  readonly points: readonly ShaperPoint[];
  /** The device's table of the curve, or `null` before it has answered. */
  readonly trace: readonly number[] | null;
  /** ⛔ The engine's playhead, drawn over the graph — or `null` where it reports none. */
  readonly playhead: ReactNode;
  readonly grid: number;
  readonly snap: boolean;
  readonly mode: EditorMode;
  /** How many times a pen repeats along its stretch. */
  readonly repeats: number;
  readonly selected: number | null;
  readonly selection: Span | null;
  readonly maxPoints: number;
  /** The editor's accessible name. */
  readonly label: string;
  readonly onSelect: (index: number | null) => void;
  readonly onSelection: (span: Span | null) => void;
  /** ⛔ The curve while a gesture moves it — `null` when it is called off. */
  readonly onDraft: (points: readonly ShaperPoint[] | null) => void;
  /** ⛔ The curve when a gesture ends — one undo step. */
  readonly onCommit: (points: readonly ShaperPoint[]) => void;
  readonly onPen: (
    pen: ShaperPen,
    from: number,
    to: number,
    start: number,
    end: number,
    repeats: number,
  ) => void;
  readonly onSelectionMove: (span: Span, dx: number, dy: number) => void;
}

type Drag =
  | { kind: 'point'; index: number; start: readonly ShaperPoint[]; moved: boolean }
  | {
      kind: 'tension';
      index: number;
      y0: number;
      t0: number;
      start: readonly ShaperPoint[];
      moved: boolean;
    }
  | { kind: 'pen'; x0: number; y0: number; x1: number; y1: number }
  | { kind: 'select'; x0: number; x1: number }
  | { kind: 'shift'; x0: number; y0: number; dx: number; dy: number; span: Span };

const PENS: Readonly<Record<'line' | 'arc' | 'sCurve', ShaperPen>> = {
  line: 'line',
  arc: 'arc',
  sCurve: 'sCurve',
};

/**
 * ⛔ Which way an upward drag bends a segment: a rising bow bulges up as its tension falls (fast
 * then slow), a falling one as it rises; every other shape counts or lifts with it.
 */
function bendSign(points: readonly ShaperPoint[], index: number): number {
  const end = points[index];
  const start = points[index - 1];
  if (end === undefined || start === undefined) return 1;
  const bow = end.segment === 'curve' || end.segment === 'power';
  return bow && end.y > start.y ? -1 : 1;
}

export function CurveEditor({
  points,
  trace,
  playhead,
  grid,
  snap,
  mode,
  repeats,
  selected,
  selection,
  maxPoints,
  label,
  onSelect,
  onSelection,
  onDraft,
  onCommit,
  onPen,
  onSelectionMove,
}: Props) {
  const { t } = useTranslation();
  const surface = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const latest = useRef<readonly ShaperPoint[] | null>(null);
  /**
   * ⚠ The point the last press landed on. With the pointer captured by the graph, a double
   * press's own target is the graph, not the point — so the press says which point it was.
   */
  const pressed = useRef<number | null>(null);
  const keys = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const [ghost, setGhost] = useState<Drag | null>(null);
  const hint = useId();

  useEffect(
    () => () => {
      if (keys.current !== undefined) clearTimeout(keys.current);
    },
    [],
  );

  const draft = (next: readonly ShaperPoint[]) => {
    latest.current = next;
    onDraft(next);
  };

  /** Where a pointer is on the graph, 0 → 1 both ways (up is up). */
  const at = (event: { clientX: number; clientY: number }) => {
    const box = surface.current?.getBoundingClientRect();
    const width = box?.width || 1;
    const height = box?.height || 1;
    return {
      x: unit((event.clientX - (box?.left ?? 0)) / width),
      y: unit(1 - (event.clientY - (box?.top ?? 0)) / height),
    };
  };
  const snapped = (x: number) => snapX(x, grid, snap);

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const handle = (event.target as Element).closest('[data-handle]');
    const { x, y } = at(event);
    let next: Drag | null = null;
    pressed.current = null;
    if (handle !== null) {
      const index = Number(handle.getAttribute('data-index'));
      if (handle.getAttribute('data-handle') === 'point') pressed.current = index;
      // ⚠ The press is held from the page (no text selected, no scroll), which also keeps the
      // focus where it was: the handle takes it here, so the arrow keys move what was pressed.
      (handle as HTMLElement).focus({ preventScroll: true });
      onSelect(index);
      next =
        handle.getAttribute('data-handle') === 'point'
          ? { kind: 'point', index, start: points, moved: false }
          : {
              kind: 'tension',
              index,
              y0: y,
              t0: points[index]?.tension ?? 0,
              start: points,
              moved: false,
            };
    } else if (mode === 'edit') {
      const inserted = insertPoint(points, snapped(x), y, maxPoints);
      if (inserted === null) return;
      onSelect(inserted.index);
      draft(inserted.points);
      next = { kind: 'point', index: inserted.index, start: inserted.points, moved: true };
    } else if (mode === 'select') {
      next =
        selection !== null && x >= selection.from && x <= selection.to
          ? { kind: 'shift', x0: x, y0: y, dx: 0, dy: 0, span: selection }
          : { kind: 'select', x0: snapped(x), x1: snapped(x) };
    } else {
      next = { kind: 'pen', x0: snapped(x), y0: y, x1: snapped(x), y1: y };
    }
    drag.current = next;
    setGhost(next);
    surface.current?.setPointerCapture?.(event.pointerId);
    event.preventDefault();
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const held = drag.current;
    if (held === null) return;
    const { x, y } = at(event);
    switch (held.kind) {
      case 'point':
        held.moved = true;
        draft(movePoint(held.start, held.index, snapped(x), y));
        break;
      case 'tension': {
        held.moved = true;
        const tension = held.t0 + (y - held.y0) * 2 * bendSign(held.start, held.index);
        draft(withTension(held.start, held.index, tension));
        break;
      }
      case 'pen':
        drag.current = { ...held, x1: snapped(x), y1: y };
        setGhost(drag.current);
        break;
      case 'select':
        drag.current = { ...held, x1: snapped(x) };
        setGhost(drag.current);
        break;
      case 'shift': {
        const raw = x - held.x0;
        const dx = snap && grid > 0 ? Math.round(raw * grid) / grid : raw;
        drag.current = { ...held, dx, dy: y - held.y0 };
        setGhost(drag.current);
        break;
      }
    }
  };

  const finish = (event: PointerEvent<HTMLDivElement>, called: boolean) => {
    const held = drag.current;
    drag.current = null;
    setGhost(null);
    if (surface.current?.hasPointerCapture?.(event.pointerId) === true) {
      surface.current.releasePointerCapture(event.pointerId);
    }
    if (held === null) return;
    if (called) {
      onDraft(null);
      return;
    }
    switch (held.kind) {
      case 'point':
      case 'tension':
        if (held.moved && latest.current !== null) onCommit(latest.current);
        break;
      case 'pen': {
        const from = Math.min(held.x0, held.x1);
        const to = Math.max(held.x0, held.x1);
        if (to - from > 1e-3 && mode !== 'edit' && mode !== 'select') {
          const [start, end] = held.x0 <= held.x1 ? [held.y0, held.y1] : [held.y1, held.y0];
          onPen(PENS[mode], from, to, start, end, repeats);
        }
        break;
      }
      case 'select': {
        const from = Math.min(held.x0, held.x1);
        const to = Math.max(held.x0, held.x1);
        onSelection(to - from > 1e-3 ? { from, to } : null);
        break;
      }
      case 'shift':
        if (held.dx !== 0 || held.dy !== 0) onSelectionMove(held.span, held.dx, held.dy);
        break;
    }
    latest.current = null;
  };

  /** ⛔ Keys move what they move at once, and write it once they rest. */
  const settle = (next: readonly ShaperPoint[]) => {
    draft(next);
    if (keys.current !== undefined) clearTimeout(keys.current);
    keys.current = setTimeout(() => {
      keys.current = undefined;
      onCommit(next);
      latest.current = null;
    }, KEYS_SETTLE_MS);
  };

  const onPointKey = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    const point = points[index];
    if (point === undefined) return;
    const along = event.shiftKey ? 0.001 : snap && grid > 0 ? 1 / grid : 0.01;
    const up = event.shiftKey ? 1 / 128 : 1 / 16;
    switch (event.key) {
      case 'ArrowLeft':
        settle(movePoint(points, index, point.x - along, point.y));
        break;
      case 'ArrowRight':
        settle(movePoint(points, index, point.x + along, point.y));
        break;
      case 'ArrowUp':
        settle(movePoint(points, index, point.x, point.y + up));
        break;
      case 'ArrowDown':
        settle(movePoint(points, index, point.x, point.y - up));
        break;
      case 'Delete':
      case 'Backspace': {
        const fewer = removePoint(points, index);
        if (fewer === null) return;
        onSelect(null);
        onCommit(fewer);
        break;
      }
      case 'Insert':
      case '+': {
        const next = points[index + 1];
        const x = next === undefined ? point.x : (point.x + next.x) / 2;
        const y = next === undefined ? point.y : (point.y + next.y) / 2;
        const more = insertPoint(points, x, y, maxPoints);
        if (more === null) return;
        onSelect(more.index);
        onCommit(more.points);
        break;
      }
      default:
        return;
    }
    event.preventDefault();
  };

  const onBendKey = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    const point = points[index];
    if (point === undefined) return;
    const step = event.shiftKey ? 0.01 : 0.05;
    if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
      const way = (event.key === 'ArrowUp' ? 1 : -1) * bendSign(points, index);
      settle(withTension(points, index, point.tension + way * step));
      event.preventDefault();
    }
  };

  const path = trace === null ? '' : tracePath(trace, WIDE, TALL);
  // ⛔ TASK-679I: the light under the curve, to the graph's foot, from the display's inks.
  const inks = usePlotInks();
  const area = path === '' ? '' : `${path} L${String(WIDE)} ${String(TALL)} L0 ${String(TALL)} Z`;
  const lines = Array.from({ length: Math.max(0, grid - 1) }, (_, at) => at + 1);
  const quarter = grid % 4 === 0 ? grid / 4 : 0;
  const shown = ghost?.kind === 'select' ? null : selection;
  const shift = ghost?.kind === 'shift' ? ghost : null;

  return (
    <div
      ref={surface}
      className="wavelyne-shaper-graph"
      dir="ltr"
      data-mode={mode}
      role="group"
      aria-label={label}
      aria-describedby={hint}
      data-testid="shaper-graph"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={(event) => {
        finish(event, false);
      }}
      onPointerCancel={(event) => {
        finish(event, true);
      }}
      onDoubleClick={() => {
        const index = pressed.current;
        pressed.current = null;
        if (index === null) return;
        const fewer = removePoint(points, index);
        if (fewer === null) return;
        onSelect(null);
        onCommit(fewer);
      }}
    >
      <span id={hint} className="wavelyne-visually-hidden">
        {t('shaperFace.editorHint')}
      </span>
      <svg
        className="wavelyne-shaper-plot"
        viewBox={`0 0 ${WIDE} ${TALL}`}
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <PlotInks inks={inks} top={0} foot={TALL} />
        {lines.map((line) => {
          const x = (line / grid) * WIDE;
          return (
            <line
              key={`v${line}`}
              className="wavelyne-shaper-grid"
              data-major={quarter > 0 && line % quarter === 0}
              x1={x}
              x2={x}
              y1={0}
              y2={TALL}
              vectorEffect="non-scaling-stroke"
            />
          );
        })}
        {[0.25, 0.5, 0.75].map((level) => (
          <line
            key={`h${level}`}
            className="wavelyne-shaper-grid"
            data-major={level === 0.5}
            x1={0}
            x2={WIDE}
            y1={(1 - level) * TALL}
            y2={(1 - level) * TALL}
            vectorEffect="non-scaling-stroke"
          />
        ))}
        {shown !== null && (
          <rect
            className="wavelyne-shaper-selection"
            x={(shown.from + (shift?.dx ?? 0)) * WIDE}
            y={-(shift?.dy ?? 0) * TALL}
            width={(shown.to - shown.from) * WIDE}
            height={TALL}
            data-testid="shaper-selection"
          />
        )}
        {ghost?.kind === 'select' && (
          <rect
            className="wavelyne-shaper-selection"
            x={Math.min(ghost.x0, ghost.x1) * WIDE}
            y={0}
            width={Math.abs(ghost.x1 - ghost.x0) * WIDE}
            height={TALL}
            data-testid="shaper-selecting"
          />
        )}
        {area !== '' && (
          <path
            className="wavelyne-look-band-fill"
            fill={`url(#${inks}-body)`}
            d={area}
            data-testid="shaper-trace-fill"
          />
        )}
        {path !== '' && (
          <path
            className="wavelyne-shaper-trace"
            d={path}
            vectorEffect="non-scaling-stroke"
            data-testid="shaper-trace"
          />
        )}
        {ghost?.kind === 'pen' && (
          <line
            className="wavelyne-shaper-pen"
            x1={ghost.x0 * WIDE}
            y1={(1 - ghost.y0) * TALL}
            x2={ghost.x1 * WIDE}
            y2={(1 - ghost.y1) * TALL}
            vectorEffect="non-scaling-stroke"
            data-testid="shaper-pen-ghost"
          />
        )}
      </svg>
      {playhead}
      {points.map((point, index) => {
        const before = points[index - 1];
        if (before === undefined || !bends(point.segment) || point.x <= before.x) return null;
        const mid = (before.x + point.x) / 2;
        const level = traceAt(trace, mid) ?? (before.y + point.y) / 2;
        return (
          <button
            key={`bend-${index}`}
            type="button"
            className="wavelyne-shaper-bend"
            data-handle="tension"
            data-index={index}
            data-selected={selected === index}
            aria-label={t('shaperFace.bendOf', { n: index, tension: point.tension.toFixed(2) })}
            style={{
              left: `${(mid * 100).toFixed(2)}%`,
              top: `${((1 - level) * 100).toFixed(2)}%`,
            }}
            data-testid={`shaper-bend-${index}`}
            onKeyDown={(event) => {
              onBendKey(event, index);
            }}
            onFocus={() => {
              onSelect(index);
            }}
          />
        );
      })}
      {points.map((point, index) => (
        <button
          key={`point-${index}`}
          type="button"
          className="wavelyne-shaper-point"
          data-handle="point"
          data-index={index}
          data-selected={selected === index}
          data-held={
            selection !== null && point.x >= selection.from && point.x <= selection.to
              ? true
              : undefined
          }
          aria-label={t('shaperFace.pointAt', {
            n: index + 1,
            x: percent(point.x),
            y: percent(point.y),
          })}
          style={{
            left: `${(point.x * 100).toFixed(2)}%`,
            top: `${((1 - point.y) * 100).toFixed(2)}%`,
          }}
          data-testid={`shaper-point-${index}`}
          onKeyDown={(event) => {
            onPointKey(event, index);
          }}
          onFocus={() => {
            onSelect(index);
          }}
        />
      ))}
    </div>
  );
}
