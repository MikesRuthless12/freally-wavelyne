/**
 * ⛔⛔ **MOTION: THE SYNTH'S MODULATION** — TASK-674 (TASK-669's sources and matrix, the face's
 * half). One kind of source at a time, by its tab: the four envelopes (each drawn as the engine
 * runs it, the newest voice's level on it), the ten LFOs (each cycle as the engine reads it, its
 * value now; a drawn one drawn here), the multi-segment envelopes, the random sources, the math
 * units, the trackers, **the matrix as a table**, and the whole synth's scales and each voice's
 * variation.
 *
 * ⛔ Every control the matrix can move is also a drop target for the dock's sources, in every
 * section; the matrix table is the keyboard's way to the same routings.
 */

import { useEffect, useRef, useState, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { CurvesView } from '../../../bindings/CurvesView';
import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import type { ShapePointView } from '../../../bindings/ShapePointView';
import type { SourceEntry } from '../../../bindings/SourceEntry';
import { IconButton } from '../../kit/IconButton';
import { Tabs } from '../../kit/Tabs';
import { Cluster } from './controls';
import { useFace } from './face';
import {
  ENVELOPES,
  LFOS,
  UNITS,
  VARIATION_BLOCKS,
  envelopeBlocks,
  lfoBlocks,
  mathIds,
  msegIds,
  randomIds,
  trackerIds,
} from './layout';
import { EnvelopeView, LINE_HEIGHT, LINE_WIDTH, LfoView } from './Lines';
import { useLive } from './live';
import { MatrixTable } from './MatrixTable';
import { Blocks } from './Sources';

type Page =
  'envelopes' | 'lfos' | 'msegs' | 'randoms' | 'maths' | 'trackers' | 'matrix' | 'variation';

/** ⚠ One empty drawing, so an LFO with none is not a new list each render. */
const UNDRAWN: readonly ShapePointView[] = [];

/** The LFO shape the face draws by hand (its place in `LFO_SHAPES`). */
const DRAWN_SHAPE = 'Drawn';

/** Numbered tabs `1 ..= count`. */
function numbered(count: number, panelId: string) {
  return Array.from({ length: count }, (_, at) => ({
    value: String(at + 1),
    label: String(at + 1),
    panelId,
    id: `${panelId}-${String(at + 1)}`,
  }));
}

/** ⛔ One envelope. */
function Envelope({ n, curves }: { readonly n: number; readonly curves: CurvesView | null }) {
  const { t } = useTranslation();
  const { device } = useFace();
  const level = useLive(device, (live) => live.envelopes[n - 1] ?? null);
  return (
    <div className="wavelyne-wt-unit" data-testid={`wt-env${String(n)}`}>
      <EnvelopeView
        line={curves?.envelopes[n - 1]}
        level={level}
        label={t('wavetable.motion.envelopeLine', { n })}
        testId={`wt-env${String(n)}-line`}
      />
      <Blocks blocks={envelopeBlocks(n)} testId={`wt-env${String(n)}-blocks`} />
    </div>
  );
}

/**
 * ⛔ **A drawn LFO's points, drawn here**: a press adds a point, a drag moves it, a press with
 * Alt (or a double press) takes it off; each change is one edit of the patch (`DrawLfo`).
 * ⚠ The first point stays at the cycle's start, as the engine asks.
 */
export function LfoDraw({
  n,
  points,
  onDraw,
}: {
  readonly n: number;
  readonly points: readonly ShapePointView[];
  readonly onDraw: (points: readonly ShapePointView[]) => void;
}) {
  const { t } = useTranslation();
  const [held, setHeld] = useState<readonly ShapePointView[]>(points);
  const moving = useRef<number | null>(null);
  useEffect(() => setHeld(points), [points]);
  const shown =
    held.length >= 2
      ? held
      : [
          { t: 0, y: 0, curve: 0, step: false },
          { t: 1, y: 0, curve: 0, step: false },
        ];
  const at = (event: PointerEvent<SVGSVGElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const x = box.width > 0 ? (event.clientX - box.left) / box.width : 0;
    const y = box.height > 0 ? 1 - ((event.clientY - box.top) / box.height) * 2 : 0;
    return { t: Math.max(0, Math.min(1, x)), y: Math.max(-1, Math.min(1, y)) };
  };
  const nearest = (where: { t: number; y: number }) => {
    let best = -1;
    let distance = 0.04;
    shown.forEach((point, index) => {
      const d = Math.hypot(point.t - where.t, (point.y - where.y) / 2);
      if (d < distance) {
        distance = d;
        best = index;
      }
    });
    return best;
  };
  const sorted = (list: readonly ShapePointView[]) => {
    const out = [...list].sort((a, b) => a.t - b.t);
    if (out[0] !== undefined) out[0] = { ...out[0], t: 0 };
    return out;
  };
  const onDown = (event: PointerEvent<SVGSVGElement>) => {
    if (event.button !== 0) return;
    const where = at(event);
    const found = nearest(where);
    if (event.altKey && found > 0) {
      const next = shown.filter((_, index) => index !== found);
      setHeld(next);
      onDraw(next);
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    if (found >= 0) {
      moving.current = found;
      return;
    }
    const next = sorted([...shown, { t: where.t, y: where.y, curve: 0, step: false }]);
    setHeld(next);
    moving.current = next.findIndex((point) => point.t === where.t && point.y === where.y);
  };
  const onMove = (event: PointerEvent<SVGSVGElement>) => {
    const index = moving.current;
    if (index === null) return;
    const where = at(event);
    setHeld((list) =>
      list.map((point, at2) =>
        at2 === index ? { ...point, t: index === 0 ? 0 : where.t, y: where.y } : point,
      ),
    );
  };
  const onUp = () => {
    if (moving.current === null) return;
    moving.current = null;
    const next = sorted(held);
    setHeld(next);
    onDraw(next);
  };
  const toX = (value: number) => value * LINE_WIDTH;
  const toY = (value: number) => ((1 - value) / 2) * LINE_HEIGHT;
  return (
    <div className="wavelyne-wt-lfo-draw">
      <svg
        className="wavelyne-wt-line wavelyne-wt-draw-pad"
        viewBox={`0 0 ${String(LINE_WIDTH)} ${String(LINE_HEIGHT)}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={t('wavetable.motion.drawLfo', { n })}
        data-testid={`wt-lfo${String(n)}-draw`}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
      >
        <path
          className="wavelyne-wt-line-path"
          d={`M${shown.map((point) => `${toX(point.t).toFixed(1)},${toY(point.y).toFixed(1)}`).join(' L')}`}
        />
        {shown.map((point, index) => (
          <circle
            key={index}
            className="wavelyne-wt-point"
            cx={toX(point.t)}
            cy={toY(point.y)}
            r={3}
          />
        ))}
      </svg>
      <IconButton
        glyph="erase"
        size="sm"
        label={t('wavetable.motion.clearDrawing', { n })}
        testId={`wt-lfo${String(n)}-clear`}
        disabled={held.length < 2}
        onClick={() => {
          setHeld([]);
          onDraw([]);
        }}
      />
    </div>
  );
}

/** ⛔ One LFO. */
function Lfo({
  n,
  curves,
  patch,
  edit,
}: {
  readonly n: number;
  readonly curves: CurvesView | null;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const { device, byId } = useFace();
  const value = useLive(device, (live) => live.lfos[n - 1] ?? null);
  const shape = byId.get(`lfo${String(n)}_shape`)?.param;
  const drawn = shape?.choices[Math.round(shape.value)] === DRAWN_SHAPE;
  return (
    <div className="wavelyne-wt-unit" data-testid={`wt-lfo${String(n)}`}>
      <LfoView
        cycle={curves?.lfos[n - 1]}
        value={value}
        label={t('wavetable.motion.lfoCycle', { n })}
        testId={`wt-lfo${String(n)}-cycle`}
      />
      {drawn && (
        <LfoDraw
          n={n}
          points={patch?.drawn[n - 1] ?? UNDRAWN}
          onDraw={(points) => void edit({ op: 'drawLfo', lfo: n - 1, points: [...points] })}
        />
      )}
      {value === undefined && (
        <p className="wavelyne-wt-note" data-testid={`wt-lfo${String(n)}-idle`}>
          {t('wavetable.motion.lfoIdle')}
        </p>
      )}
      <Blocks blocks={lfoBlocks(n)} testId={`wt-lfo${String(n)}-blocks`} />
    </div>
  );
}

/** ⛔ Four units of one kind, each its own group. */
function Units({
  label,
  ids,
  testId,
}: {
  readonly label: (n: number) => string;
  readonly ids: (n: number) => readonly string[];
  readonly testId: string;
}) {
  return (
    <div className="wavelyne-wt-blocks" data-testid={testId}>
      {Array.from({ length: UNITS }, (_, at) => (
        <Cluster
          key={at}
          label={label(at + 1)}
          ids={ids(at + 1)}
          testId={`${testId}-${String(at + 1)}`}
        />
      ))}
    </div>
  );
}

/** ⛔⛔ **The motion section.** */
export function MotionSection({
  curves,
  patch,
  sources,
  edit,
  pending,
  onPendingDone,
}: {
  readonly curves: CurvesView | null;
  readonly patch: PatchView | null;
  readonly sources: readonly SourceEntry[];
  readonly edit: (edit: PatchEdit) => Promise<void>;
  /** ⛔ A source pressed in the dock — the matrix opens with it chosen. */
  readonly pending: number | null;
  readonly onPendingDone: () => void;
}) {
  const { t } = useTranslation();
  const [page, setPage] = useState<Page>('envelopes');
  const [envelope, setEnvelope] = useState('1');
  const [lfo, setLfo] = useState('1');
  useEffect(() => {
    if (pending !== null) setPage('matrix');
  }, [pending]);
  const panelId = 'wt-motion-page';
  const unitPanel = 'wt-motion-unit';
  return (
    <div className="wavelyne-wt-motion" data-testid="wt-motion">
      <Tabs
        label={t('wavetable.motion.label')}
        value={page}
        onChange={setPage}
        testId="wt-motion-pages"
        tabs={(
          [
            ['envelopes', t('wavetable.motion.envelopes')],
            ['lfos', t('wavetable.motion.lfos')],
            ['msegs', t('wavetable.motion.msegs')],
            ['randoms', t('wavetable.motion.randoms')],
            ['maths', t('wavetable.motion.maths')],
            ['trackers', t('wavetable.motion.trackers')],
            ['matrix', t('wavetable.motion.matrix')],
            ['variation', t('wavetable.motion.variation')],
          ] as const
        ).map(([value, label]) => ({ value, label, panelId, id: `${panelId}-${value}` }))}
      />
      <div
        id={panelId}
        role="tabpanel"
        className="wavelyne-wt-page"
        data-testid={`wt-motion-${page}`}
      >
        {page === 'envelopes' && (
          <>
            <Tabs
              label={t('wavetable.motion.whichEnvelope')}
              value={envelope}
              onChange={setEnvelope}
              testId="wt-motion-envelope"
              tabs={numbered(ENVELOPES, unitPanel)}
            />
            <div id={unitPanel} role="tabpanel">
              <Envelope n={Number(envelope)} curves={curves} />
            </div>
          </>
        )}
        {page === 'lfos' && (
          <>
            <Tabs
              label={t('wavetable.motion.whichLfo')}
              value={lfo}
              onChange={setLfo}
              testId="wt-motion-lfo"
              tabs={numbered(LFOS, unitPanel)}
            />
            <div id={unitPanel} role="tabpanel">
              <Lfo n={Number(lfo)} curves={curves} patch={patch} edit={edit} />
            </div>
          </>
        )}
        {page === 'msegs' && (
          <>
            <p className="wavelyne-wt-note">{t('wavetable.motion.msegNote')}</p>
            <Units
              label={(n) => t('wavetable.motion.msegN', { n })}
              ids={msegIds}
              testId="wt-msegs"
            />
          </>
        )}
        {page === 'randoms' && (
          <Units
            label={(n) => t('wavetable.motion.randomN', { n })}
            ids={randomIds}
            testId="wt-randoms"
          />
        )}
        {page === 'maths' && (
          <Units
            label={(n) => t('wavetable.motion.mathN', { n })}
            ids={mathIds}
            testId="wt-maths"
          />
        )}
        {page === 'trackers' && (
          <Units
            label={(n) => t('wavetable.motion.trackerN', { n })}
            ids={trackerIds}
            testId="wt-trackers"
          />
        )}
        {page === 'matrix' && (
          <MatrixTable
            matrix={patch?.matrix ?? []}
            sources={sources}
            pending={pending}
            onEdit={(change) => void edit(change)}
            onPendingDone={onPendingDone}
          />
        )}
        {page === 'variation' && <Blocks blocks={VARIATION_BLOCKS} testId="wt-variation" />}
      </div>
      <p className="wavelyne-wt-note">{t('wavetable.motion.dragHint')}</p>
    </div>
  );
}
