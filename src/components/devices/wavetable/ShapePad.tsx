/**
 * ⛔⛔ **A DRAWN SHAPE, DRAWN HERE** — TASK-674: the one pad an LFO's cycle, a tracker's curve and
 * a warp slot's Curve Map are drawn on.
 *
 * - **The hand**: press to add a point, drag to move it, Alt-press (or a double press) to take it
 *   off. A gesture is ONE edit of the patch, sent when the press lets go.
 * - **The keyboard**: the chosen point's place, level and bend in number fields, its step a
 *   toggle, its removal a cap — each change one edit.
 * - **What is drawn**: the engine's own line through the drawing (`wavetable_curves`, the shape
 *   as a voice reads it — every bend and step), and the points to hold. ⚠ Until the engine's line
 *   arrives the points are joined by straight lines — the points themselves are the patch's own
 *   data, never a stand-in.
 */

import { useEffect, useRef, useState, type MouseEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { ShapePointView } from '../../../bindings/ShapePointView';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { added, changed, moved, nearest, removed, type Place } from './shapes';

/** The pad's own units. */
export const PAD_WIDTH = 480;
export const PAD_HEIGHT = 160;

interface Props {
  /** The drawing as the patch holds it (empty: nothing drawn). */
  readonly points: readonly ShapePointView[];
  /** What an undrawn shape starts from. */
  readonly base: readonly ShapePointView[];
  /** ⛔ The engine's own line through it, evenly along the pad, `-1 ..= 1` — or nothing yet. */
  readonly line?: readonly number[] | undefined;
  /** The pad's name. */
  readonly label: string;
  /** What the clear cap says. */
  readonly clearLabel: string;
  /** Test ids' stem: `<stem>-draw`, `<stem>-clear`, `<stem>-point` … */
  readonly testId: string;
  /** ⛔ One gesture's drawing — fewer than two points takes it off. */
  readonly onDraw: (points: ShapePointView[]) => void;
}

/** A percentage as the fields show it. */
const percent = (value: number) => Math.round(value * 1_000) / 10;

/** ⛔⛔ **The pad.** */
export function ShapePad({ points, base, line, label, clearLabel, testId, onDraw }: Props) {
  const { t } = useTranslation();
  const [held, setHeld] = useState<readonly ShapePointView[]>(points);
  const [chosen, setChosen] = useState(0);
  const moving = useRef<number | null>(null);
  /** Whether the gesture under way has changed anything (a press that only chose sends none). */
  const dirty = useRef(false);
  useEffect(() => setHeld(points), [points]);
  const drawn = held.length >= 2;
  const shown = drawn ? held : base;
  const index = Math.min(chosen, shown.length - 1);
  const point = shown[index];

  const at = (event: MouseEvent<SVGSVGElement>): Place => {
    const box = event.currentTarget.getBoundingClientRect();
    const x = box.width > 0 ? (event.clientX - box.left) / box.width : 0;
    const y = box.height > 0 ? 1 - ((event.clientY - box.top) / box.height) * 2 : 0;
    return { t: Math.max(0, Math.min(1, x)), y: Math.max(-1, Math.min(1, y)) };
  };
  const send = (next: ShapePointView[]) => {
    setHeld(next);
    onDraw(next);
  };
  const onDown = (event: PointerEvent<SVGSVGElement>) => {
    if (event.button !== 0) return;
    const place = at(event);
    const found = nearest(shown, place);
    if (event.altKey) {
      if (found > 0) takeOff(found);
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    dirty.current = false;
    if (found >= 0) {
      moving.current = found;
      setChosen(found);
      return;
    }
    const grown = added(shown, place);
    if (grown.at < 0) return;
    dirty.current = true;
    setHeld(grown.points);
    setChosen(grown.at);
    moving.current = grown.at;
  };
  const takeOff = (which: number) => {
    send(removed(shown, which));
    setChosen(Math.max(0, which - 1));
  };
  const onMove = (event: PointerEvent<SVGSVGElement>) => {
    const which = moving.current;
    if (which === null) return;
    const place = at(event);
    dirty.current = true;
    setHeld((list) => moved(list.length >= 2 ? list : base, which, place));
  };
  const onUp = () => {
    if (moving.current === null) return;
    moving.current = null;
    if (dirty.current) onDraw([...(held.length >= 2 ? held : base)]);
    dirty.current = false;
  };

  const toX = (value: number) => value * PAD_WIDTH;
  const toY = (value: number) => ((1 - Math.max(-1, Math.min(1, value))) / 2) * PAD_HEIGHT;
  // ⚠ Mid-edit (a drag, or an edit not yet answered) the engine's line is the last drawing's:
  // the points are joined instead, dashed, until the answer and its line arrive.
  const engine =
    held === points && line !== undefined && line.length >= 2
      ? `M${line.map((v, n) => `${toX(n / (line.length - 1)).toFixed(1)},${toY(v).toFixed(1)}`).join(' L')}`
      : null;
  const joined = `M${shown.map((p) => `${toX(p.t).toFixed(1)},${toY(p.y).toFixed(1)}`).join(' L')}`;
  const change = (change: Partial<ShapePointView>) => send(changed(shown, index, change));

  return (
    <div className="wavelyne-wt-shape" data-testid={testId}>
      <svg
        className="wavelyne-wt-line wavelyne-wt-draw-pad"
        viewBox={`0 0 ${String(PAD_WIDTH)} ${String(PAD_HEIGHT)}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${label}. ${t('wavetable.draw.hint')}`}
        data-testid={`${testId}-draw`}
        data-drawn={drawn ? 'true' : 'false'}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
        onDoubleClick={(event) => {
          const found = nearest(shown, at(event));
          if (found > 0) takeOff(found);
        }}
      >
        <line
          className="wavelyne-wt-line-zero"
          x1={0}
          x2={PAD_WIDTH}
          y1={PAD_HEIGHT / 2}
          y2={PAD_HEIGHT / 2}
        />
        <path
          className="wavelyne-wt-line-path"
          data-kind={engine === null ? 'joined' : 'engine'}
          data-testid={`${testId}-line`}
          d={engine ?? joined}
        />
        {shown.map((each, at2) => (
          <circle
            key={at2}
            className="wavelyne-wt-point"
            data-chosen={at2 === index ? 'true' : undefined}
            data-testid={`${testId}-point-${String(at2 + 1)}`}
            cx={toX(each.t)}
            cy={toY(each.y)}
            r={at2 === index ? 5 : 4}
          />
        ))}
      </svg>
      {point !== undefined && (
        <div className="wavelyne-wt-controls wavelyne-wt-shape-fields">
          <NumberField
            label={t('wavetable.draw.point')}
            value={index + 1}
            min={1}
            max={shown.length}
            width="5em"
            testId={`${testId}-point`}
            onCommit={(n) => setChosen(n - 1)}
          />
          <NumberField
            label={t('wavetable.draw.along')}
            value={percent(point.t)}
            min={0}
            max={100}
            step={0.1}
            unit="%"
            width="7em"
            disabled={index === 0}
            testId={`${testId}-along`}
            onCommit={(value) => change({ t: value / 100 })}
          />
          <NumberField
            label={t('wavetable.draw.level')}
            value={percent(point.y)}
            min={-100}
            max={100}
            step={0.1}
            unit="%"
            width="7em"
            testId={`${testId}-level`}
            onCommit={(value) => change({ y: value / 100 })}
          />
          <NumberField
            label={t('wavetable.draw.bend')}
            value={percent(point.curve)}
            min={-100}
            max={100}
            step={1}
            unit="%"
            width="7em"
            testId={`${testId}-bend`}
            onCommit={(value) => change({ curve: value / 100 })}
          />
          <div className="wavelyne-wt-switch">
            <IconToggle
              glyph="pause"
              size="sm"
              label={t('wavetable.draw.step')}
              testId={`${testId}-step`}
              on={point.step}
              onChange={(step) => change({ step })}
            />
            <span className="wavelyne-wt-switch-name" aria-hidden="true">
              {t('wavetable.draw.step')}
            </span>
          </div>
          <IconButton
            glyph="trash"
            size="sm"
            label={t('wavetable.draw.remove')}
            testId={`${testId}-remove`}
            disabled={index === 0 || shown.length <= 2}
            onClick={() => takeOff(index)}
          />
          <IconButton
            glyph="erase"
            size="sm"
            label={clearLabel}
            testId={`${testId}-clear`}
            disabled={!drawn}
            onClick={() => send([])}
          />
        </div>
      )}
    </div>
  );
}
