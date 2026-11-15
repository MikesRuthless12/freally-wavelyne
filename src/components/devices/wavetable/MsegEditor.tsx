/**
 * ⛔⛔ **A MULTI-SEGMENT ENVELOPE'S NODE EDITOR** — TASK-674 (TASK-669's envelopes, drawn).
 *
 * - **The pad**: time along, level up. The line is the engine's own (`wavetable_curves`'
 *   `msegs`: `Mseg::value` once through, every segment's kind and curve as a voice plays it);
 *   the loop is a band behind it; each node is a point to hold, the start a square on the left
 *   edge, and each bendable segment has a diamond at its middle to bend it.
 * - **The hand**: press empty space to add a node there (the segment it lands in is split),
 *   drag a node to move it (held between its neighbours: nothing after it moves in time), drag a
 *   diamond up or down to bend its segment, Alt-press (or double press) a node to take it out.
 *   A gesture is ONE edit (`drawMseg`), sent when the press lets go.
 * - **The keyboard**: the chosen node's kind, length, level, curve and setting, the start level
 *   and the loop in fields; add, remove, and back to the default shape as caps.
 *
 * ⛔ Every edit is shaped by `mseg.ts` so the engine's `Mseg::new` takes it.
 */

import { useEffect, useRef, useState, type MouseEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { MsegDrawing } from '../../../bindings/MsegDrawing';
import type { MsegLine } from '../../../bindings/MsegLine';
import type { MsegView } from '../../../bindings/MsegView';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { LedWord } from '../../kit/Panel';
import { useFace, valueOf } from './face';
import {
  CURVED_KINDS,
  SET_KINDS,
  SEGMENT_KINDS,
  addedNode,
  begins,
  changedNode,
  ends,
  movedNode,
  movedStart,
  removedNode,
  total,
  withLoop,
  type SegmentKind,
} from './mseg';
import { PAD_HEIGHT, PAD_WIDTH } from './ShapePad';

/** How near a press must be to a handle to hold it, pad units. */
const REACH = 12;
/** How far a drag bends a segment fully, pad units. */
const BEND_SPAN = 60;

/** A segment kind's name. */
function kindName(t: TFunction, kind: SegmentKind): string {
  switch (kind) {
    case 'line':
      return t('wavetable.mseg.kinds.line');
    case 'hold':
      return t('wavetable.mseg.kinds.hold');
    case 'sCurve':
      return t('wavetable.mseg.kinds.sCurve');
    case 'bump':
      return t('wavetable.mseg.kinds.bump');
    case 'sine':
      return t('wavetable.mseg.kinds.sine');
    case 'triangle':
      return t('wavetable.mseg.kinds.triangle');
    case 'square':
      return t('wavetable.mseg.kinds.square');
    case 'stairs':
      return t('wavetable.mseg.kinds.stairs');
    case 'smoothStairs':
      return t('wavetable.mseg.kinds.smoothStairs');
    default:
      return t('wavetable.mseg.kinds.random');
  }
}

/** What the hand holds. */
type Hold =
  | { readonly kind: 'node'; readonly index: number }
  | { readonly kind: 'start' }
  | { readonly kind: 'bend'; readonly index: number; readonly y: number; readonly from: number };

const percent = (value: number) => Math.round(value * 1_000) / 10;

/** A bend handle's diamond around (`x`, `y`). */
const diamond = (x: number, y: number) =>
  [
    [x, y - 4.5],
    [x + 4.5, y],
    [x, y + 4.5],
    [x - 4.5, y],
  ]
    .map(([px, py]) => `${(px ?? 0).toFixed(1)},${(py ?? 0).toFixed(1)}`)
    .join(' ');

interface Props {
  /** Which, `1 ..= 4`. */
  readonly n: number;
  /** As the patch holds it. */
  readonly view: MsegView | undefined;
  /** ⛔ The engine's own line through it, or nothing yet. */
  readonly line: MsegLine | undefined;
  /** ⛔ One gesture's drawing, or `null` for the default shape again. */
  readonly onDraw: (drawing: MsegDrawing | null) => void;
}

/** ⛔⛔ **The editor.** */
export function MsegEditor({ n, view, line, onDraw }: Props) {
  const { t } = useTranslation();
  const { byId } = useFace();
  const [held, setHeld] = useState<MsegDrawing | null>(view?.drawing ?? null);
  const [chosen, setChosen] = useState(0);
  const hand = useRef<Hold | null>(null);
  const dirty = useRef(false);
  /** ⚠ The time scale held still while a gesture is under way, so the pad never slides under
   * the pointer as the last node is dragged out. */
  const frozen = useRef<number | null>(null);
  useEffect(() => setHeld(view?.drawing ?? null), [view]);
  if (held === null || view === undefined) return null;
  const drawing = held;
  const stem = `wt-mseg${String(n)}`;
  const index = Math.min(chosen, drawing.nodes.length - 1);
  const node = drawing.nodes[index];
  const tempo = valueOf(byId, `mseg${String(n)}_tempo`) >= 0.5;
  const unit = tempo ? t('wavetable.mseg.beats') : 's';
  // ⚠ Room past the end to add a node there.
  const span = frozen.current ?? Math.max(total(drawing) * 1.15, 0.05);
  const marks = ends(drawing);
  const toX = (time: number) => (time / span) * PAD_WIDTH;
  const toY = (level: number) => ((1 - Math.max(-1, Math.min(1, level))) / 2) * PAD_HEIGHT;
  const fromX = (x: number) => (x / PAD_WIDTH) * span;
  const fromY = (y: number) => 1 - (y / PAD_HEIGHT) * 2;

  const at = (event: MouseEvent<SVGSVGElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    return {
      x: box.width > 0 ? ((event.clientX - box.left) / box.width) * PAD_WIDTH : 0,
      y: box.height > 0 ? ((event.clientY - box.top) / box.height) * PAD_HEIGHT : 0,
    };
  };
  const bendable = (kind: number) => CURVED_KINDS.includes(kind);
  /** The handle under a press: a node, the start, or a segment's bend. */
  const under = (x: number, y: number): Hold | null => {
    let best: Hold | null = null;
    let distance = REACH;
    const near = (hx: number, hy: number, hold: Hold) => {
      const d = Math.hypot(hx - x, hy - y);
      if (d < distance) {
        distance = d;
        best = hold;
      }
    };
    near(0, toY(drawing.start), { kind: 'start' });
    drawing.nodes.forEach((each, place) => {
      near(toX(marks[place] ?? 0), toY(each.level), { kind: 'node', index: place });
      if (bendable(each.kind)) {
        const before = place === 0 ? drawing.start : (drawing.nodes[place - 1]?.level ?? 0);
        const middle = (begins(drawing, place) + (marks[place] ?? 0)) / 2;
        near(toX(middle), toY((before + each.level) / 2), {
          kind: 'bend',
          index: place,
          y,
          from: each.curve,
        });
      }
    });
    return best;
  };
  const send = (next: MsegDrawing | null) => {
    if (next !== null) setHeld(next);
    onDraw(next);
  };
  const takeOff = (which: number) => {
    send(removedNode(drawing, which));
    setChosen(Math.max(0, which - 1));
  };
  const onDown = (event: PointerEvent<SVGSVGElement>) => {
    if (event.button !== 0) return;
    const { x, y } = at(event);
    const found = under(x, y);
    if (event.altKey) {
      if (found?.kind === 'node') takeOff(found.index);
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    dirty.current = false;
    frozen.current = span;
    if (found !== null) {
      hand.current = found;
      if (found.kind !== 'start') setChosen(found.index);
      return;
    }
    const grown = addedNode(drawing, fromX(x), fromY(y));
    if (grown.at < 0) return;
    dirty.current = true;
    setHeld(grown.drawing);
    setChosen(grown.at);
    hand.current = { kind: 'node', index: grown.at };
  };
  const onMove = (event: PointerEvent<SVGSVGElement>) => {
    const holding = hand.current;
    if (holding === null) return;
    const { x, y } = at(event);
    dirty.current = true;
    setHeld((was) => {
      if (was === null) return was;
      switch (holding.kind) {
        case 'start':
          return movedStart(was, fromY(y));
        case 'node':
          return movedNode(was, holding.index, fromX(x), fromY(y));
        default:
          return changedNode(was, holding.index, {
            curve: holding.from + (holding.y - y) / BEND_SPAN,
          });
      }
    });
  };
  const onUp = () => {
    // ⚠ Let go whatever the press held (a full envelope adds nothing, but froze the scale).
    frozen.current = null;
    if (hand.current === null) return;
    hand.current = null;
    if (dirty.current) onDraw(drawing);
    dirty.current = false;
  };

  // ⚠ Mid-edit the engine's line is the last drawing's: the nodes are joined instead.
  const settled = drawing === view.drawing;
  const engine =
    settled && line !== undefined && line.points.length >= 2 && line.length > 0
      ? `M${line.points
          .map(
            (v, k) =>
              `${toX((k / (line.points.length - 1)) * line.length).toFixed(1)},${toY(v).toFixed(1)}`,
          )
          .join(' L')}`
      : `M0,${toY(drawing.start).toFixed(1)} L${drawing.nodes
          .map(
            (each, place) => `${toX(marks[place] ?? 0).toFixed(1)},${toY(each.level).toFixed(1)}`,
          )
          .join(' L')}`;
  const loopFrom = toX(begins(drawing, drawing.loopStart));
  const loopTo = toX(marks[drawing.loopEnd] ?? 0);
  const change = (next: MsegDrawing) => send(next);
  const loopMode = Math.round(valueOf(byId, `mseg${String(n)}_loop`, 2));

  return (
    <div className="wavelyne-wt-mseg" data-testid={stem}>
      <div className="wavelyne-wt-key">
        {view.drawn ? (
          <LedWord state="on" testId={`${stem}-drawn`}>
            {t('wavetable.mseg.drawn')}
          </LedWord>
        ) : (
          <LedWord state="off" testId={`${stem}-default`}>
            {t('wavetable.motion.msegNote')}
          </LedWord>
        )}
      </div>
      <svg
        className="wavelyne-wt-line wavelyne-wt-draw-pad"
        viewBox={`0 0 ${String(PAD_WIDTH)} ${String(PAD_HEIGHT)}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${t('wavetable.mseg.pad', { n })}. ${t('wavetable.mseg.hint')}`}
        data-testid={`${stem}-pad`}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
        onDoubleClick={(event) => {
          const { x, y } = at(event);
          const found = under(x, y);
          if (found?.kind === 'node') takeOff(found.index);
        }}
      >
        {loopMode !== 0 && (
          <rect
            className="wavelyne-wt-loop-band"
            data-testid={`${stem}-loop`}
            x={loopFrom}
            y={0}
            width={Math.max(1, loopTo - loopFrom)}
            height={PAD_HEIGHT}
          />
        )}
        <line
          className="wavelyne-wt-line-zero"
          x1={0}
          x2={PAD_WIDTH}
          y1={PAD_HEIGHT / 2}
          y2={PAD_HEIGHT / 2}
        />
        <path
          className="wavelyne-wt-line-path"
          data-kind={settled && line !== undefined ? 'engine' : 'joined'}
          data-testid={`${stem}-line`}
          d={engine}
        />
        <rect
          className="wavelyne-wt-point"
          data-testid={`${stem}-start-point`}
          x={-4}
          y={toY(drawing.start) - 4}
          width={8}
          height={8}
        />
        {drawing.nodes.map((each, place) => {
          const before = place === 0 ? drawing.start : (drawing.nodes[place - 1]?.level ?? 0);
          const middle = (begins(drawing, place) + (marks[place] ?? 0)) / 2;
          return (
            <g key={place}>
              {bendable(each.kind) && (
                <polygon
                  className="wavelyne-wt-bend"
                  data-testid={`${stem}-bend-${String(place + 1)}`}
                  points={diamond(toX(middle), toY((before + each.level) / 2))}
                />
              )}
              <circle
                className="wavelyne-wt-point"
                data-chosen={place === index ? 'true' : undefined}
                data-testid={`${stem}-node-${String(place + 1)}`}
                cx={toX(marks[place] ?? 0)}
                cy={toY(each.level)}
                r={place === index ? 5 : 4}
              />
            </g>
          );
        })}
      </svg>
      {node !== undefined && (
        <div className="wavelyne-wt-controls wavelyne-wt-shape-fields">
          <NumberField
            label={t('wavetable.mseg.node')}
            value={index + 1}
            min={1}
            max={drawing.nodes.length}
            width="5em"
            testId={`${stem}-node`}
            onCommit={(value) => setChosen(value - 1)}
          />
          <Dropdown
            label={t('wavetable.mseg.kind')}
            testId={`${stem}-kind`}
            value={String(node.kind)}
            options={SEGMENT_KINDS.map((kind, place) => ({
              value: String(place),
              label: kindName(t, kind),
            }))}
            onChange={(value) => change(changedNode(drawing, index, { kind: Number(value) }))}
          />
          <NumberField
            label={t('wavetable.mseg.length')}
            value={Math.round(node.duration * 1_000) / 1_000}
            min={0}
            max={600}
            step={0.001}
            unit={unit}
            width="8em"
            testId={`${stem}-length`}
            onCommit={(duration) => change(changedNode(drawing, index, { duration }))}
          />
          <NumberField
            label={t('wavetable.mseg.level')}
            value={percent(node.level)}
            min={-100}
            max={100}
            step={0.1}
            unit="%"
            width="7em"
            testId={`${stem}-level`}
            onCommit={(level) => change(changedNode(drawing, index, { level: level / 100 }))}
          />
          <NumberField
            label={t('wavetable.mseg.curve')}
            value={percent(node.curve)}
            min={-100}
            max={100}
            unit="%"
            width="7em"
            testId={`${stem}-curve`}
            onCommit={(curve) => change(changedNode(drawing, index, { curve: curve / 100 }))}
          />
          <NumberField
            label={t('wavetable.mseg.setting')}
            value={percent(node.setting)}
            min={0}
            max={100}
            unit="%"
            width="7em"
            disabled={!SET_KINDS.includes(node.kind)}
            testId={`${stem}-setting`}
            onCommit={(setting) => change(changedNode(drawing, index, { setting: setting / 100 }))}
          />
          <NumberField
            label={t('wavetable.mseg.start')}
            value={percent(drawing.start)}
            min={-100}
            max={100}
            step={0.1}
            unit="%"
            width="7em"
            testId={`${stem}-start`}
            onCommit={(level) => change(movedStart(drawing, level / 100))}
          />
          <NumberField
            label={t('wavetable.mseg.loopFrom')}
            value={drawing.loopStart + 1}
            min={1}
            max={drawing.nodes.length}
            width="5em"
            testId={`${stem}-loop-from`}
            onCommit={(from) => change(withLoop(drawing, from - 1, drawing.loopEnd))}
          />
          <NumberField
            label={t('wavetable.mseg.loopTo')}
            value={drawing.loopEnd + 1}
            min={1}
            max={drawing.nodes.length}
            width="5em"
            testId={`${stem}-loop-to`}
            onCommit={(to) => change(withLoop(drawing, drawing.loopStart, to - 1))}
          />
          <IconButton
            glyph="add"
            size="sm"
            label={t('wavetable.mseg.add')}
            testId={`${stem}-add`}
            disabled={drawing.nodes.length >= 128}
            onClick={() => {
              // ⚠ Halfway along the chosen segment, at the level between its two ends.
              const before = index === 0 ? drawing.start : (drawing.nodes[index - 1]?.level ?? 0);
              const grown = addedNode(
                drawing,
                (begins(drawing, index) + (marks[index] ?? 0)) / 2,
                (before + node.level) / 2,
              );
              if (grown.at < 0) return;
              send(grown.drawing);
              setChosen(grown.at);
            }}
          />
          <IconButton
            glyph="trash"
            size="sm"
            label={t('wavetable.mseg.remove')}
            testId={`${stem}-remove`}
            disabled={drawing.nodes.length <= 1}
            onClick={() => takeOff(index)}
          />
          <IconButton
            glyph="refresh"
            size="sm"
            label={t('wavetable.mseg.reset', { n })}
            testId={`${stem}-reset`}
            disabled={!view.drawn}
            onClick={() => {
              setChosen(0);
              send(null);
            }}
          />
        </div>
      )}
    </div>
  );
}
